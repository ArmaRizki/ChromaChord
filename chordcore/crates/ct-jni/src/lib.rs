//! JNI bridge for the Android app.
//!
//! One shared [`Engine`] lives for the process lifetime: creating the ONNX
//! session is expensive and the model does not change between songs. The app
//! decodes audio with `MediaExtractor`/`MediaCodec`, so this crate never links
//! a file decoder.
//!
//! Four calls cross the boundary:
//!
//! * `init(assetDir)` — load the model, dictionary and CQT plans once,
//! * `analyzePcm16(shorts, sampleRate, channels, progress)` — downmix, resample
//!   to 22 050 Hz if needed, run the pipeline, and return the schema-v3 report
//!   as JSON; `progress` is called while it runs,
//! * `arrange(json, transpose, capo, simplify, onBass, diagrams)` — apply the
//!   display controls to a cached report, in microseconds.
//!
//! Every entry point catches panics and turns them into a Java exception, so a
//! bug in the engine cannot take the app down silently.

use ct_arrange::{arrange, Arrangement};
use ct_cqt::{RationalResampler, SAMPLE_RATE};
use ct_engine::{Assets, Engine, ProgressStage, Report};
use jni::objects::{JClass, JObject, JShortArray, JString, JValue};
use jni::sys::{jboolean, jint, jstring};
use jni::JNIEnv;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

static ENGINE: OnceLock<Mutex<Engine>> = OnceLock::new();

fn fail(env: &mut JNIEnv<'_>, message: impl AsRef<str>) -> jstring {
    let _ = env.throw_new("java/lang/RuntimeException", message.as_ref());
    std::ptr::null_mut()
}

fn to_jstring(env: &mut JNIEnv<'_>, value: String) -> jstring {
    match env.new_string(value) {
        Ok(text) => text.into_raw(),
        Err(error) => fail(env, format!("cannot allocate Java string: {error}")),
    }
}

fn read_string(env: &mut JNIEnv<'_>, value: &JString<'_>) -> Result<String, String> {
    env.get_string(value)
        .map(|text| text.to_string_lossy().into_owned())
        .map_err(|error| format!("cannot read Java string: {error}"))
}

/// Call the Kotlin progress listener.
///
/// A listener exception must not abort the analysis or leave a pending
/// exception on the JNI thread, so it is cleared and the pipeline continues.
fn notify_progress(
    env: &mut JNIEnv<'_>,
    callback: &JObject<'_>,
    stage: ProgressStage,
    fraction: f32,
) {
    if callback.is_null() {
        return;
    }
    let result = env.call_method(
        callback,
        "onProgress",
        "(IF)V",
        &[
            JValue::Int(stage as i32),
            JValue::Float(fraction.clamp(0.0, 1.0)),
        ],
    );
    if result.is_err() {
        let _ = env.exception_clear();
    }
}

/// Load the engine from an extracted asset directory.
///
/// The directory must contain `lv_chordia.onnx`, `chords.json` and `dsp/`.
#[no_mangle]
pub extern "system" fn Java_id_chromachord_native_NativeBridge_init<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    asset_dir: JString<'local>,
) -> jstring {
    let outcome = catch_unwind(AssertUnwindSafe(|| -> Result<String, String> {
        let dir = read_string(&mut env, &asset_dir)?;
        let base = PathBuf::from(dir);
        let assets = Assets {
            dsp_dir: base.join("dsp"),
            dict_path: base.join("chords.json"),
            model_path: base.join("lv_chordia.onnx"),
        };
        let engine = Engine::open(&assets).map_err(|error| error.to_string())?;
        // A second call is harmless: the first engine stays.
        let _ = ENGINE.set(Mutex::new(engine));
        Ok(format!(
            "chordcore {} ({} dictionary entries)",
            env!("CARGO_PKG_VERSION"),
            ENGINE
                .get()
                .map(|e| e.lock().map(|e| e.dictionary_len()).unwrap_or(0))
                .unwrap_or(0)
        ))
    }));

    match outcome {
        Ok(Ok(message)) => to_jstring(&mut env, message),
        Ok(Err(message)) => fail(&mut env, message),
        Err(_) => fail(&mut env, "native engine panicked while loading assets"),
    }
}

/// Analyse interleaved 16-bit PCM at any sample rate. Returns the report JSON.
#[no_mangle]
pub extern "system" fn Java_id_chromachord_native_NativeBridge_analyzePcm16<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    samples: JShortArray<'local>,
    sample_count: jint,
    sample_rate: jint,
    channels: jint,
    callback: JObject<'local>,
) -> jstring {
    let outcome = catch_unwind(AssertUnwindSafe(|| -> Result<String, String> {
        if sample_rate <= 0 {
            return Err(format!("invalid sample rate {sample_rate}"));
        }
        if channels <= 0 {
            return Err(format!("invalid channel count {channels}"));
        }

        notify_progress(&mut env, &callback, ProgressStage::Reading, 0.0);

        let length = env
            .get_array_length(&samples)
            .map_err(|error| format!("cannot read sample count: {error}"))?;
        if sample_count <= 0 || sample_count > length {
            return Err(format!(
                "invalid sample count {sample_count} (array holds {length})"
            ));
        }

        let mut interleaved = vec![0i16; sample_count as usize];
        env.get_short_array_region(&samples, 0, &mut interleaved)
            .map_err(|error| format!("cannot read samples: {error}"))?;

        // Downmix while converting to float, so the engine only ever sees mono.
        let channels = channels as usize;
        let mut pcm: Vec<f32> = Vec::with_capacity(interleaved.len() / channels);
        for frame in interleaved.chunks_exact(channels) {
            let sum: i32 = frame.iter().map(|s| *s as i32).sum();
            pcm.push(sum as f32 / (channels as f32 * 32768.0));
        }
        notify_progress(&mut env, &callback, ProgressStage::Reading, 0.5);

        if sample_rate as u32 != SAMPLE_RATE {
            pcm = RationalResampler::new(sample_rate as u32, SAMPLE_RATE).process(&pcm);
        }
        if pcm.is_empty() {
            return Err("resampling produced no samples".into());
        }
        notify_progress(&mut env, &callback, ProgressStage::Reading, 1.0);

        let engine = ENGINE
            .get()
            .ok_or_else(|| "native engine is not initialised".to_string())?;
        let mut engine = engine
            .lock()
            .map_err(|_| "native engine lock is poisoned".to_string())?;

        // The CQT callback runs once per frame. Crossing JNI that often would
        // cost more than the report is worth, so only stage changes, 1-point
        // advances and 100 ms heartbeats are forwarded.
        let mut last_stage = -1i32;
        let mut last_fraction = -1.0f32;
        let mut last_sent = Instant::now() - Duration::from_secs(1);
        let mut progress = |stage: ProgressStage, fraction: f32| {
            let code = stage as i32;
            let force = code != last_stage || fraction <= 0.0 || fraction >= 1.0;
            let advanced = fraction >= last_fraction + 0.01;
            let heartbeat = last_sent.elapsed() >= Duration::from_millis(100);
            if force || advanced || heartbeat {
                notify_progress(&mut env, &callback, stage, fraction);
                last_stage = code;
                last_fraction = fraction;
                last_sent = Instant::now();
            }
        };

        let analysis = engine
            .analyze_pcm_with_progress(&pcm, SAMPLE_RATE, &mut progress)
            .map_err(|error| error.to_string())?;
        let mut report = analysis.report();
        report.audio.channels = Some(1);

        serde_json::to_string(&report).map_err(|error| error.to_string())
    }));

    match outcome {
        Ok(Ok(json)) => to_jstring(&mut env, json),
        Ok(Err(message)) => fail(&mut env, message),
        Err(_) => fail(&mut env, "native engine panicked during analysis"),
    }
}

/// Apply transpose, capo and simplification to a cached report.
#[no_mangle]
pub extern "system" fn Java_id_chromachord_native_NativeBridge_arrange<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    report_json: JString<'local>,
    transpose: jint,
    capo: jint,
    simplify: jboolean,
    on_bass: jboolean,
    diagrams: jboolean,
) -> jstring {
    let outcome = catch_unwind(AssertUnwindSafe(|| -> Result<String, String> {
        let json = read_string(&mut env, &report_json)?;
        let report: Report = serde_json::from_str(&json)
            .map_err(|error| format!("cannot read the cached report: {error}"))?;

        let arrangement = Arrangement {
            transpose: transpose.clamp(-6, 6) as i8,
            capo: capo.clamp(0, 7) as u8,
            simplify: simplify != 0,
            on_bass: on_bass != 0,
            diagrams: diagrams != 0,
        };

        let arranged = arrange(&report, &arrangement).map_err(|error| error.to_string())?;
        serde_json::to_string(&arranged).map_err(|error| error.to_string())
    }));

    match outcome {
        Ok(Ok(json)) => to_jstring(&mut env, json),
        Ok(Err(message)) => fail(&mut env, message),
        Err(_) => fail(&mut env, "native engine panicked while arranging"),
    }
}

/// Version string, so the app can show which engine it is running.
#[no_mangle]
pub extern "system" fn Java_id_chromachord_native_NativeBridge_version<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jstring {
    to_jstring(&mut env, env!("CARGO_PKG_VERSION").to_string())
}
