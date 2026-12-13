'use strict';
/*
 * Chord Tracker (jp.co.yamaha.emi.chordtracker) — Frida instrumentation
 * ---------------------------------------------------------------------
 * Semua simbol berasal dari `rabin2 -E libChordTracker.so` dan sudah
 * diverifikasi lewat disassembly (lihat ANALYSIS-native.md).
 *
 * Pakai:
 *   frida -U -f jp.co.yamaha.emi.chordtracker -l chordtracker-hooks.js --no-pause
 *   frida -U jp.co.yamaha.emi.chordtracker -l chordtracker-hooks.js
 *
 * Keluaran:
 *   console (JSON per baris) + file JSONL di CFG.outFile
 *   adb pull /sdcard/Download/ct-hooks.jsonl
 *
 * Skrip menunggu libChordTracker.so termuat sebelum memasang hook.
 * Simbol yang gagal dipasang dilaporkan di awal; skrip tetap jalan.
 */

var CFG = {
    outFile:        '/sdcard/Download/ct-hooks.jsonl',
    maxLines:       300000,

    dumpDict:       true,   // dump index -> code begitu DictParser dibuat
    /* kamus berisi tepat 3518 entri (indeks 0..3517). Memprobe di luar
       rentang itu akan MENYISIPKAN kunci baru (nilai 0) ke std::map,
       yang bisa mengubah hasil getLastId(). Jangan dinaikkan tanpa alasan. */
    dictProbe:      3518,

    logDictGetId:   4000,   // batas baris getId(index)
    logRootData:    2000,   // batas baris getChordRootData / getChordTypeData

    logViterbi:     true,
    maxStates:      20000,
    logTransitions: true,
    logMidi:        true,
    logWrappers:    true
};

var SYM = {
    dictCtor:     '_ZN6cchord10DictParserC2ERKNSt6__ndk112basic_stringIcNS1_11char_traitsIcEENS1_9allocatorIcEEEE',
    dictGetId:    '_ZN6cchord10DictParser5getIdEi',
    dictLastId:   '_ZN6cchord10DictParser9getLastIdEv',

    viterbi:      '_ZN4maha10OfflineHmm7viterbiEv',
    getNumData:   '_ZNK4maha10OfflineHmm10getNumDataEv',
    getMLIndex:   '_ZNK4maha10OfflineHmm12getMLIndexAtEi',

    trans:        '_ZN4maha10OfflineHmm24setChordTransitionInKeyCEiiiid',
    analyzeMeter: '_ZN4maha11MahaOffline12analyzeMeterERiS1_',

    setAccel:     '_ZN12AnalyzedInfo17setAccelChordDataE17AnalyzedChordDatai',
    setupMidi:    '_ZN17AnalyzedChordData18setupMidiChordDataEhhhh',
    rootData:     '_ZN17AnalyzedChordData8rootDataEv',

    wrapperCtor:  '_ZN24AnalyzedChordDataWrapperC2E12CIChordRoot_12CIChordType_S0_',

    getRootData:  'getChordRootData',
    getTypeData:  'getChordTypeData',

    previewRoot:  'nativeGetPreviewChordRoot',
    previewType:  'nativeGetPreviewChordType'
};

var MODULE = 'libChordTracker.so';

/* ------------------------------------------------------------------ */
/* util                                                                */
/* ------------------------------------------------------------------ */

var mod = null;
var attached = [];
var failed = [];
var lineCount = 0;
var seq = 0;
var file = null;
var installed = false;

try {
    file = new File(CFG.outFile, 'a');
} catch (e) {
    file = null;
}

function emit(kind, obj) {
    if (lineCount >= CFG.maxLines) {
        if (lineCount === CFG.maxLines) {
            lineCount++;
            console.log('[ct] batas ' + CFG.maxLines + ' baris tercapai, log dihentikan');
        }
        return;
    }
    lineCount++;
    obj.k = kind;
    obj.n = ++seq;

    var line;
    try {
        line = JSON.stringify(obj);
    } catch (e) {
        return;
    }

    if (file) {
        try {
            file.write(line + '\n');
            if ((lineCount % 32) === 0) file.flush();
        } catch (e) { /* biarkan */ }
    }
    console.log(line);
}

function addr(name) {
    if (mod) {
        try {
            var a = mod.findExportByName(name);
            if (a) return a;
        } catch (e) { /* lanjut */ }
    }
    try { return Module.findGlobalExportByName(name); } catch (e) {}
    try { return Module.findExportByName(null, name); } catch (e) {}
    return null;
}

function hook(name, label, callbacks) {
    var a = addr(name);
    if (!a) {
        failed.push(label);
        return null;
    }
    try {
        Interceptor.attach(a, callbacks);
        attached.push(label);
        return a;
    } catch (e) {
        failed.push(label + ' (' + e.message + ')');
        return null;
    }
}

function readStdString(p) {
    if (!p || p.isNull()) return null;
    /* libc++ std::string: __long { char* data; size_t size; size_t cap; }
       __short { char data[23]; unsigned char size; } — coba keduanya. */
    try {
        var sz = p.add(8).readU64().toNumber();
        if (sz > 0 && sz < 0x1000) {
            var ptr = p.readPointer();
            if (!ptr.isNull()) {
                var s = ptr.readUtf8String(sz);
                if (s) return s;
            }
        }
    } catch (e) { /* lanjut ke SSO */ }
    try { return p.readCString(23); } catch (e) {}
    return null;
}

function u32(v) {
    try { return v.toInt32() >>> 0; } catch (e) { return null; }
}

/* ------------------------------------------------------------------ */
/* state lintas hook                                                   */
/* ------------------------------------------------------------------ */

var dictThis = null;
var getIdFn = null;
var lastIdFn = null;
var getNumDataFn = null;
var getMLIndexFn = null;

var dictGetIdLogs = 0;
var rootDataLogs = 0;
var transSeen = {};
var transLogged = 0;
var dumping = false;

/* ------------------------------------------------------------------ */
/* definisi hook                                                       */
/* ------------------------------------------------------------------ */

function dumpDictionary() {
    if (!CFG.dumpDict || !dictThis) return;

    var a = addr(SYM.dictGetId);
    if (!a) return;
    try { getIdFn = new NativeFunction(a, 'int', ['pointer', 'int']); } catch (e) { return; }

    var l = addr(SYM.dictLastId);
    if (l) {
        try { lastIdFn = new NativeFunction(l, 'int', ['pointer']); } catch (e) { lastIdFn = null; }
    }

    var lastId = -1;
    if (lastIdFn) {
        try { lastId = lastIdFn(dictThis); } catch (e) {}
    }

    var values = [];
    dumping = true;
    for (var i = 0; i < CFG.dictProbe; i++) {
        try { values.push(getIdFn(dictThis, i)); } catch (e) { break; }
    }
    dumping = false;

    emit('dict.dump', { lastId: lastId, count: values.length, values: values });
}

function installHooks() {
    /* 1. kamus -------------------------------------------------- */

    hook(SYM.dictCtor, 'DictParser::DictParser', {
        onEnter: function (args) {
            dictThis = args[0];
            this.path = readStdString(args[1]);
        },
        onLeave: function (retval) {
            emit('dict.ctor', { path: this.path, ptr: dictThis ? dictThis.toString() : null });
            dumpDictionary();
        }
    });

    hook(SYM.dictGetId, 'DictParser::getId', {
        onEnter: function (args) {
            if (dumping) return;
            if (dictGetIdLogs >= CFG.logDictGetId) return;
            this.idx = args[1].toInt32();
            this.log = true;
            dictGetIdLogs++;
        },
        onLeave: function (retval) {
            if (!this.log) return;
            emit('dict.getId', { index: this.idx, code: retval.toInt32() });
        }
    });

    /* 2. MAHA --------------------------------------------------- */

    hook(SYM.analyzeMeter, 'MahaOffline::analyzeMeter', {
        onEnter: function (args) {
            this.p1 = args[1];
            this.p2 = args[2];
        },
        onLeave: function (retval) {
            var num = -1, den = -1;
            try { num = this.p1.readS32(); } catch (e) {}
            try { den = this.p2.readS32(); } catch (e) {}
            emit('meter', { num: num, den: den });
        }
    });

    hook(SYM.trans, 'OfflineHmm::setChordTransitionInKeyC', {
        onEnter: function (args) {
            if (!CFG.logTransitions) return;

            var i = args[1].toInt32();
            var j = args[2].toInt32();
            var phase = args[3].toInt32();
            var arg4 = args[4].toInt32();

            /* meter BUKAN argumen: dibaca dari this+0x50 (lihat 0x5de3d8) */
            var meter = -1;
            try { meter = args[0].add(0x50).readS32(); } catch (e) {}

            var w = null;
            try {
                var d = this.context.d0;
                w = (d && d.readDouble) ? d.readDouble() : d;
            } catch (e) {}

            var key = i + ':' + j + ':' + phase + ':' + meter + ':' + arg4;
            if (transSeen[key]) { transSeen[key]++; return; }
            transSeen[key] = 1;
            if (++transLogged > 4000) return;

            emit('hmm.transition', {
                i: i, j: j, phase: phase, arg4: arg4, meter: meter, weight: w
            });
        }
    });

    hook(SYM.viterbi, 'OfflineHmm::viterbi', {
        onEnter: function (args) {
            this.self = args[0];
        },
        onLeave: function (retval) {
            if (!CFG.logViterbi) return;

            var self = this.self;

            if (!getNumDataFn) {
                var a = addr(SYM.getNumData);
                if (a) { try { getNumDataFn = new NativeFunction(a, 'int', ['pointer']); } catch (e) {} }
            }
            if (!getMLIndexFn) {
                var b = addr(SYM.getMLIndex);
                if (b) { try { getMLIndexFn = new NativeFunction(b, 'int', ['pointer', 'int']); } catch (e) {} }
            }

            var n = 0;
            if (getNumDataFn) { try { n = getNumDataFn(self); } catch (e) { n = 0; } }

            if (n <= 0 || n > CFG.maxStates || !getMLIndexFn) {
                emit('viterbi', { n: n, states: null });
                return;
            }

            var states = [];
            for (var i = 0; i < n; i++) {
                try { states.push(getMLIndexFn(self, i)); } catch (e) { break; }
            }
            emit('viterbi', { n: n, states: states });
        }
    });

    /* 3. pivot hasil per beat ----------------------------------- */

    hook(SYM.setAccel, 'AnalyzedInfo::setAccelChordData', {
        onEnter: function (args) {
            var p = args[1];
            var rec = { beat: args[2].toInt32() };
            try {
                rec.root = p.add(8).readS32();
                rec.type = p.add(12).readS32();
                rec.bass = p.add(16).readS32();
                rec.acc = p.add(0x20).readS32();
            } catch (e) {}
            emit('chord.beat', rec);
        }
    });

    hook(SYM.setupMidi, 'AnalyzedChordData::setupMidiChordData', {
        onEnter: function (args) {
            if (!CFG.logMidi) return;
            emit('midi.setup', {
                a: args[1].toInt32() & 0xff,
                b: args[2].toInt32() & 0xff,
                c: args[3].toInt32() & 0xff,
                d: args[4].toInt32() & 0xff
            });
        }
    });

    hook(SYM.rootData, 'AnalyzedChordData::rootData', {
        onLeave: function (retval) {
            if (rootDataLogs >= CFG.logRootData) return;
            rootDataLogs++;
            emit('chord.rootData', {
                root: u32(retval) & 0xffff,
                accidental: u32(retval.shr(32)) & 0xffff
            });
        }
    });

    hook(SYM.wrapperCtor, 'AnalyzedChordDataWrapper::ctor', {
        onEnter: function (args) {
            if (!CFG.logWrappers) return;
            emit('chord.wrapper', {
                root: args[1].toInt32(),
                type: args[2].toInt32(),
                bass: args[3].toInt32()
            });
        }
    });

    /* 4. konversi kode -> root/tipe ----------------------------- */

    hook(SYM.getRootData, 'getChordRootData', {
        onEnter: function (args) {
            this.code = args[0].toInt32();
            this.transpose = args[3].toInt32();
        },
        onLeave: function (retval) {
            if (rootDataLogs >= CFG.logRootData) return;
            rootDataLogs++;
            emit('code.root', {
                code: this.code,
                transpose: this.transpose,
                root: u32(retval) & 0xffff,
                accidental: u32(retval.shr(32)) & 0xffff
            });
        }
    });

    hook(SYM.getTypeData, 'getChordTypeData', {
        onEnter: function (args) {
            this.type = args[0].toInt32();
            this.flag = args[1].toInt32();
        },
        onLeave: function (retval) {
            if (rootDataLogs >= CFG.logRootData) return;
            rootDataLogs++;
            emit('type.data', {
                type: this.type,
                flag: this.flag,
                lo: u32(retval) & 0xffff,
                hi: u32(retval.shr(32)) & 0xffff
            });
        }
    });

    /* 5. jalur one-shot (saran chord) --------------------------- */
    /* Keduanya bukan getter berindeks: keduanya membaca objek preview
       global (bl sharedWrapper) lalu mengembalikan satu byte. */

    hook(SYM.previewRoot, 'nativeGetPreviewChordRoot', {
        onLeave: function (retval) {
            emit('preview.root', { root: retval.toInt32() & 0xff });
        }
    });

    hook(SYM.previewType, 'nativeGetPreviewChordType', {
        onLeave: function (retval) {
            emit('preview.type', { type: retval.toInt32() & 0xff });
        }
    });

    installed = true;
    summary();
}

function summary() {
    console.log('[ct] modul     : ' + (mod ? mod.name + ' @ ' + mod.base : 'belum termuat'));
    console.log('[ct] terpasang : ' + attached.length + ' -> ' + attached.join(', '));
    if (failed.length) {
        console.log('[ct] gagal     : ' + failed.length + ' -> ' + failed.join(' | '));
    }
    console.log('[ct] keluaran  : ' + (file ? CFG.outFile : 'console saja'));
}

/* ------------------------------------------------------------------ */
/* tunggu modul, lalu pasang                                           */
/* ------------------------------------------------------------------ */

function boot() {
    var m = Process.findModuleByName(MODULE);
    if (m) {
        mod = m;
        console.log('[ct] ' + m.name + ' @ ' + m.base + ' (' + m.size + ' byte)');
        installHooks();
        return;
    }

    console.log('[ct] menunggu ' + MODULE + ' ...');
    var iv = setInterval(function () {
        var m2 = Process.findModuleByName(MODULE);
        if (!m2) return;
        clearInterval(iv);
        mod = m2;
        console.log('[ct] ' + m2.name + ' @ ' + m2.base + ' (' + m2.size + ' byte)');
        if (!installed) installHooks();
    }, 100);
}

rpc.exports = {
    summary: function () {
        return {
            attached: attached,
            failed: failed,
            lines: lineCount,
            file: CFG.outFile,
            dictPtr: dictThis ? dictThis.toString() : null
        };
    },
    flush: function () {
        if (file) { try { file.flush(); } catch (e) {} }
        return lineCount;
    }
};

boot();
