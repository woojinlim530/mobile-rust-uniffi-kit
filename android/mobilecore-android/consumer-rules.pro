# Mandatory for release APKs/AABs using UniFFI + JNA.
# Without these rules, R8 shrinks JNA callback classes and triggers UnsatisfiedLinkError / AbstractMethodError at runtime.
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class uniffi.** { *; }
-keepclassmembers class uniffi.** { *; }
-dontwarn java.awt.*
