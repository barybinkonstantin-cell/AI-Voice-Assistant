use anyhow::{bail, Context, Result};
use std::path::Path;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

#[cfg(any(target_os = "windows", test))]
#[derive(Debug, Clone, PartialEq, Eq)]
enum ComputeBackend {
    Vulkan { device_id: i32, name: String },
    CpuFallback,
}

#[cfg(any(target_os = "windows", test))]
fn select_compute_backend(devices: &[(i32, String)]) -> ComputeBackend {
    devices
        .first()
        .map(|(device_id, name)| ComputeBackend::Vulkan {
            device_id: *device_id,
            name: name.clone(),
        })
        .unwrap_or(ComputeBackend::CpuFallback)
}

fn context_parameters() -> WhisperContextParameters<'static> {
    #[allow(unused_mut)]
    let mut parameters = WhisperContextParameters::default();

    #[cfg(target_os = "windows")]
    {
        let devices = whisper_rs::vulkan::list_devices()
            .into_iter()
            .map(|device| (device.id, device.name))
            .collect::<Vec<_>>();
        match select_compute_backend(&devices) {
            ComputeBackend::Vulkan { device_id, name } => {
                log::info!("Локальный Whisper использует Vulkan GPU: {name}");
                parameters.use_gpu(true).gpu_device(device_id);
            }
            ComputeBackend::CpuFallback => {
                log::warn!(
                    "Vulkan GPU не найден. Локальный Whisper использует медленный CPU-режим"
                );
                parameters.use_gpu(false);
            }
        }
    }

    parameters
}

fn cpu_thread_count(available: usize) -> i32 {
    available.saturating_sub(1).clamp(1, 8) as i32
}

pub fn validate_audio(samples: &[f32]) -> Result<()> {
    if samples.is_empty() {
        bail!("Запись пустая. Попробуйте записать голос ещё раз.");
    }

    Ok(())
}

pub fn transcribe_samples(model_path: &Path, samples: &[f32]) -> Result<String> {
    validate_audio(samples)?;

    if !model_path.is_file() {
        bail!("Локальная модель не установлена. Скачайте её в настройках.");
    }

    let context = WhisperContext::new_with_params(model_path, context_parameters())
        .context("Не удалось загрузить локальную модель Whisper")?;
    let mut state = context
        .create_state()
        .context("Не удалось подготовить локальное распознавание")?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    let available_threads = std::thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(1);
    params.set_n_threads(cpu_thread_count(available_threads));
    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    params.set_no_timestamps(true);
    params.set_suppress_blank(true);
    params.set_language(None);

    state
        .full(params, samples)
        .context("Не удалось распознать запись локально")?;

    let mut transcript = String::new();
    for segment in state.as_iter() {
        transcript.push_str(
            segment
                .to_str()
                .context("Не удалось прочитать результат локального распознавания")?,
        );
    }

    let transcript = transcript.trim().to_owned();
    if transcript.is_empty() {
        bail!("Не удалось распознать речь: результат пустой.");
    }

    Ok(transcript)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_missing_model_before_loading_whisper() {
        let error = transcribe_samples(
            std::path::Path::new("/missing/ggml-small.bin"),
            &[0.0; 1600],
        )
        .unwrap_err();
        assert!(error.to_string().contains("не установлена"));
    }

    #[test]
    fn rejects_empty_audio() {
        let error = validate_audio(&[]).unwrap_err();
        assert!(error.to_string().contains("пустая"));
    }

    #[test]
    fn cpu_thread_count_keeps_one_core_free_and_caps_heavy_work() {
        assert_eq!(cpu_thread_count(1), 1);
        assert_eq!(cpu_thread_count(4), 3);
        assert_eq!(cpu_thread_count(32), 8);
    }

    #[test]
    fn portable_cpu_build_keeps_the_fast_greedy_decoder() {
        let source = include_str!("local_whisper.rs");
        let greedy_constructor = ["SamplingStrategy", "Greedy { best_of: 1 }"].join("::");
        let beam_search_constructor = ["SamplingStrategy", "BeamSearch"].join("::");

        assert!(source.contains(&greedy_constructor));
        assert!(!source.contains(&beam_search_constructor));
    }

    #[test]
    fn windows_prefers_the_first_vulkan_device() {
        let backend = select_compute_backend(&[(2, "NVIDIA GeForce GT 650M".into())]);

        assert_eq!(
            backend,
            ComputeBackend::Vulkan {
                device_id: 2,
                name: "NVIDIA GeForce GT 650M".into(),
            }
        );
    }

    #[test]
    fn windows_falls_back_to_cpu_when_vulkan_has_no_device() {
        assert_eq!(select_compute_backend(&[]), ComputeBackend::CpuFallback);
    }
}
