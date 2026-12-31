use crate::speech::{Model, SAMPLE_RATE};
use jni::{
    JNIEnv,
    objects::{JClass, JShortArray, JString},
    sys::jstring,
};

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_boli_MainActivity_nativeTranscribe(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    model_path: JString<'_>,
    vad_path: JString<'_>,
    language: JString<'_>,
    audio: JShortArray<'_>,
    count: i32,
) -> jstring {
    let result = (|| -> Result<String, String> {
        let model_path: String = env.get_string(&model_path).map_err(display)?.into();
        let vad_path: String = env.get_string(&vad_path).map_err(display)?.into();
        let language: String = env.get_string(&language).map_err(display)?.into();
        if count <= 0
            || count > SAMPLE_RATE as i32 * 30
            || count > env.get_array_length(&audio).map_err(display)?
        {
            return Err("Expected up to 30 seconds of 16 kHz mono PCM".into());
        }
        let model = Model::load(model_path, vad_path)?;
        let mut session = model.session(&language)?;
        let mut chunk = vec![0; SAMPLE_RATE as usize];
        for offset in (0..count).step_by(chunk.len()) {
            let length = (count - offset).min(SAMPLE_RATE as i32) as usize;
            let slice = &mut chunk[..length];
            env.get_short_array_region(&audio, offset, slice)
                .map_err(display)?;
            session.push_pcm16(slice);
        }
        session.finish()
    })();
    match result.and_then(|text| env.new_string(text).map_err(display)) {
        Ok(text) => text.into_raw(),
        Err(error) => {
            if !env.exception_check().unwrap_or(true) {
                let _ = env.throw_new("java/io/IOException", error);
            }
            std::ptr::null_mut()
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_boli_MainActivity_nativeLanguages(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    model_path: JString<'_>,
    vad_path: JString<'_>,
) -> jstring {
    let result = (|| -> Result<String, String> {
        let model_path: String = env.get_string(&model_path).map_err(display)?.into();
        let vad_path: String = env.get_string(&vad_path).map_err(display)?.into();
        let model = Model::load(model_path, vad_path)?;
        Ok(model.languages().join(","))
    })();
    match result.and_then(|text| env.new_string(text).map_err(display)) {
        Ok(text) => text.into_raw(),
        Err(error) => {
            if !env.exception_check().unwrap_or(true) {
                let _ = env.throw_new("java/io/IOException", error);
            }
            std::ptr::null_mut()
        }
    }
}

fn display(error: jni::errors::Error) -> String {
    error.to_string()
}
