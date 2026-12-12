//! Android secure backend: AES-256-GCM via the Kotlin `SecureAuthKv`
//! object (AndroidKeyStore key, ciphertext files in `noBackupFilesDir`).
//!
//! JNI contract (plan COMMON-1): the Kotlin class is resolved through the
//! Application classloader (the system loader cannot see app classes —
//! same mechanism as `share_intake::take_android_pending`), and Kotlin
//! exceptions are mapped back to [`AuthStoreError`]: a pending exception
//! whose class name contains `DecryptException` becomes
//! `AuthStoreError::Decrypt`, everything else `Backend`. The pending
//! exception is always cleared here; nothing may unwind across JNI
//! (release builds abort on panic, ADR-063 policy).

use jni::{
    JNIEnv, JavaVM,
    errors::Error as JniError,
    objects::{JClass, JObject, JString, JValue},
};

use crate::auth_store::{AuthKvStore, AuthStoreError};

const CLASS_NAME: &str = "net.uwuwu.origa.SecureAuthKv";

pub struct AndroidSecureKv;

fn map_java_error(env: &mut JNIEnv, err: JniError) -> AuthStoreError {
    if env.exception_check().unwrap_or(false) {
        // JNI forbids most calls while an exception is pending (ART aborts
        // the calling thread on checkJNI builds): capture the exception,
        // clear it first, and only then inspect its class. Calling
        // get_object_class/call_method with the exception still pending
        // is what crashed the Android smoke run (uwuwu#1903).
        let name = match env.exception_occurred() {
            Ok(exc) => {
                let _ = env.exception_clear();
                env.get_object_class(&exc)
                    .and_then(|cls| {
                        env.call_method(&cls, "getName", "()Ljava/lang/String;", &[])
                            .and_then(|v| v.l())
                    })
                    .map(|obj| {
                        let jstring: JString = obj.into();
                        env.get_string(&jstring)
                            .map(|s| String::from(s))
                            .unwrap_or_default()
                    })
                    .unwrap_or_default()
            },
            Err(_) => {
                let _ = env.exception_clear();
                String::new()
            },
        };
        tracing::error!("[auth-store] SecureAuthKv Java exception: {name} ({err})");
        if name.contains("DecryptException") {
            return AuthStoreError::Decrypt(format!("SecureAuthKv decrypt failed: {name}"));
        }
        if !name.is_empty() {
            return AuthStoreError::Backend(format!("SecureAuthKv failed: {name}"));
        }
    }
    AuthStoreError::Backend(format!("SecureAuthKv JNI error: {err}"))
}

fn with_env<R>(
    f: impl FnOnce(&mut JNIEnv, &JClass) -> Result<R, AuthStoreError>,
) -> Result<R, AuthStoreError> {
    let vm: JavaVM = crate::android_context::java_vm()
        .ok_or_else(|| AuthStoreError::Backend("JavaVM unavailable".to_string()))?;
    let mut attached = vm
        .attach_current_thread()
        .map_err(|e| AuthStoreError::Backend(format!("JNI attach failed: {e}")))?;
    let env: &mut JNIEnv = &mut attached;
    let class = resolve_class(env)?;
    let result = f(env, &class);
    // Never hand a pending Java exception back to the VM: a leak here is
    // an ART abort on the next JNI call from this thread. Error paths
    // that did not go through map_java_error (string conversion, etc.)
    // rely on this guard.
    if result.is_err() && env.exception_check().unwrap_or(false) {
        tracing::error!("[auth-store] SecureAuthKv left a pending Java exception; clearing");
        let _ = env.exception_clear();
    }
    result
}

fn resolve_class<'local>(env: &mut JNIEnv<'local>) -> Result<JClass<'local>, AuthStoreError> {
    let app_context: JObject = crate::android_context::app_context()
        .ok_or_else(|| AuthStoreError::Backend("Application context unavailable".to_string()))?;
    let class_loader = env
        .call_method(
            &app_context,
            "getClassLoader",
            "()Ljava/lang/ClassLoader;",
            &[],
        )
        .map_err(|e| map_java_error(env, e))?
        .l()
        .map_err(|e| map_java_error(env, e))?;
    let class_name = env
        .new_string(CLASS_NAME)
        .map_err(|e| AuthStoreError::Backend(format!("JNI new_string failed: {e}")))?;
    // NB: the 2-arg forName(String, ClassLoader) overload does not
    // exist on Android (desktop JDK only) — GetStaticMethodID threw
    // NoSuchMethodError on every resolve (tester S6 round 2). The
    // 3-arg form with initialize=true is the only loader-taking
    // overload android.jar carries.
    let class_obj = env
        .call_static_method(
            "java/lang/Class",
            "forName",
            "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
            &[
                JValue::Object(&class_name),
                JValue::Bool(jni::sys::JNI_TRUE),
                JValue::Object(&class_loader),
            ],
        )
        .map_err(|e| map_java_error(env, e))?
        .l()
        .map_err(|e| map_java_error(env, e))?;
    Ok(class_obj.into())
}

fn jstring_arg<'local>(
    env: &mut JNIEnv<'local>,
    value: &str,
) -> Result<JString<'local>, AuthStoreError> {
    env.new_string(value)
        .map_err(|e| AuthStoreError::Backend(format!("JNI new_string failed: {e}")))
}

impl AuthKvStore for AndroidSecureKv {
    fn get(&self, key: &str) -> Result<Option<String>, AuthStoreError> {
        with_env(|env, class| {
            let arg = jstring_arg(env, key)?;
            let value = env
                .call_static_method(
                    class,
                    "get",
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    &[JValue::Object(&arg)],
                )
                .map_err(|e| map_java_error(env, e))?
                .l()
                .map_err(|e| map_java_error(env, e))?;
            if value.is_null() {
                return Ok(None);
            }
            let jstring: JString = value.into();
            let text = env.get_string(&jstring).map_err(|e| {
                AuthStoreError::Backend(format!("JNI string conversion failed: {e}"))
            })?;
            Ok(Some(String::from(text)))
        })
    }

    fn set(&self, key: &str, value: &str) -> Result<(), AuthStoreError> {
        with_env(|env, class| {
            let k = jstring_arg(env, key)?;
            let v = jstring_arg(env, value)?;
            env.call_static_method(
                class,
                "set",
                "(Ljava/lang/String;Ljava/lang/String;)V",
                &[JValue::Object(&k), JValue::Object(&v)],
            )
            .map_err(|e| map_java_error(env, e))?;
            Ok(())
        })
    }

    fn delete(&self, key: &str) -> Result<(), AuthStoreError> {
        with_env(|env, class| {
            let arg = jstring_arg(env, key)?;
            env.call_static_method(
                class,
                "delete",
                "(Ljava/lang/String;)V",
                &[JValue::Object(&arg)],
            )
            .map_err(|e| map_java_error(env, e))?;
            Ok(())
        })
    }
}
