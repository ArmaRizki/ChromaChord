# R8 runs on release builds (and on debug with `-PminifyDebug`, which is how the
# rules get exercised on the x86_64 emulator).
#
# The JNI boundary is reached by name from C, so it cannot be renamed. Every
# other call into native code is a direct Kotlin call and needs no rule.

-keepclasseswithmembernames class id.chromachord.native.NativeBridge {
    native <methods>;
}

# The analysis callback is called from C through its interface method name.
-keep interface id.chromachord.native.AnalysisProgressCallback {
    *;
}

-keep class * implements id.chromachord.native.AnalysisProgressCallback {
    public void onProgress(int, float);
}
