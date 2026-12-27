# Keep JNI bridge methods and signature intact
-keep class ru.sinitsada.govorun.asr.TinyAsrNative {
    native <methods>;
    *;
}

# Keep kotlinx.serialization generated serializers & data classes
-keepattributes *Annotation*, InnerClasses
-dontnote kotlinx.serialization.AnnotationsKt
-keepclassmembers class kotlinx.serialization.json.** {
    *** Companion;
}
-keepclasseswithmembers class kotlinx.serialization.json.** {
    kotlinx.serialization.KSerializer serializer(...);
}
-keep,includedescriptorclasses class ru.sinitsada.govorun.model.**$$serializer { *; }
-keepclassmembers class ru.sinitsada.govorun.model.** {
    *** Companion;
}
-keepclasseswithmembers class ru.sinitsada.govorun.model.** {
    kotlinx.serialization.KSerializer serializer(...);
}
-keep,includedescriptorclasses class ru.sinitsada.govorun.data.**$$serializer { *; }
-keepclassmembers class ru.sinitsada.govorun.data.** {
    *** Companion;
}
-keepclasseswithmembers class ru.sinitsada.govorun.data.** {
    kotlinx.serialization.KSerializer serializer(...);
}
