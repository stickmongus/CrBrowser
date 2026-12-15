# Keep kotlinx.serialization generated serializers & CrBrowser data models
-keepattributes *Annotation*, InnerClasses
-dontnote kotlinx.serialization.AnnotationsKt
-keepclassmembers class kotlinx.serialization.json.** {
    *** Companion;
}
-keepclasseswithmembers class kotlinx.serialization.json.** {
    kotlinx.serialization.KSerializer serializer(...);
}
-keep,includedescriptorclasses class com.crbrowser.mobile.data.**$$serializer { *; }
-keepclassmembers class com.crbrowser.mobile.data.** {
    *** Companion;
}
-keepclasseswithmembers class com.crbrowser.mobile.data.** {
    kotlinx.serialization.KSerializer serializer(...);
}
