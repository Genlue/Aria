-keepattributes *Annotation*
-keepclassmembers class * {
    @android.webkit.JavascriptInterface <methods>;
}
-keep class com.aria.music.lx.LxRuntimeEngine$JsBridge { *; }
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keepclassmembers class * extends com.sun.jna.Structure { *; }
-keepclassmembers class * extends com.sun.jna.Callback { *; }
-keep class uniffi.aria_uniffi.** { *; }
-keepclassmembers class uniffi.aria_uniffi.** { *; }
-dontwarn java.awt.**
-dontwarn com.sun.jna.**
-dontwarn org.codehaus.mojo.animal_sniffer.IgnoreJRERequirement
