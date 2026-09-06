use image::codecs::gif::GifDecoder;
use image::{AnimationDecoder, DynamicImage};
use std::fs::File;
use std::io::BufReader;
use std::time::{Duration, Instant};

pub struct GifFrame {
    pub image: DynamicImage,
    pub delay: Duration,
}

pub struct GifPlayer {
    frames: Vec<GifFrame>,
    current_frame: usize,
    last_update: Instant,
    speed_multiplier: f32,
}

impl GifPlayer {
    pub fn new(path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let file = File::open(path)?;
        let reader = BufReader::new(file);
        let decoder = GifDecoder::new(reader)?;
        let frames_iter = decoder.into_frames();

        let mut frames = Vec::new();

        for frame_result in frames_iter {
            let frame = frame_result?;
            let (numer, denom) = frame.delay().numer_denom_ms();
            let delay = Duration::from_millis(numer.checked_div(denom).unwrap_or(numer) as u64);

            frames.push(GifFrame {
                image: DynamicImage::ImageRgba8(frame.into_buffer()),
                delay,
            });
        }

        if frames.is_empty() {
            return Err("No frames found in GIF".into());
        }

        Ok(Self {
            frames,
            current_frame: 0,
            last_update: Instant::now(),
            speed_multiplier: 1.0,
        })
    }

    pub fn set_speed(&mut self, speed: f32) {
        self.speed_multiplier = speed.max(0.1);
    }

    pub fn get_current_image(&mut self) -> Option<&DynamicImage> {
        if self.frames.is_empty() {
            return None;
        }

        let frame = &self.frames[self.current_frame];
        let mut scaled_delay = frame.delay.as_secs_f32() / self.speed_multiplier;

        // Handle super fast speeds or 0 delay
        if scaled_delay <= 0.001 {
            scaled_delay = 0.033; // Default to ~30fps if invalid
        }

        if self.last_update.elapsed().as_secs_f32() >= scaled_delay {
            self.current_frame = (self.current_frame + 1) % self.frames.len();
            self.last_update = Instant::now();
            return Some(&self.frames[self.current_frame].image);
        }

        None
    }

    pub fn force_get_image(&self) -> &DynamicImage {
        &self.frames[self.current_frame].image
    }
}

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

pub struct VideoPlayer {
    current_image: Arc<Mutex<DynamicImage>>,
    speed_multiplier: Arc<AtomicU32>,
    is_running: Arc<AtomicBool>,
    has_first_frame: Arc<AtomicBool>,
    _thread: Option<std::thread::JoinHandle<()>>,
    local_copy: DynamicImage,
}

unsafe impl Send for VideoPlayer {}
unsafe impl Sync for VideoPlayer {}

impl Drop for VideoPlayer {
    fn drop(&mut self) {
        self.is_running.store(false, Ordering::Relaxed);
    }
}

impl VideoPlayer {
    pub fn new(path: &str) -> Result<Self, String> {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use std::time::Duration;
        use windows::Win32::Media::MediaFoundation::{
            IMFAttributes, MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE,
            MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_SOURCE_READERF_ENDOFSTREAM, MF_VERSION,
            MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Video, MFStartup,
            MFVideoFormat_RGB32,
        };
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        use windows::core::{Interface, PCWSTR};

        log::info!("Initializing VideoPlayer for: {}", path);

        let path_wide: Vec<u16> = OsStr::new(path)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let _url_string = String::from_utf16_lossy(&path_wide);

        // Setup initial image
        let current_image = Arc::new(Mutex::new(DynamicImage::new_rgba8(1920, 1080)));
        let is_running = Arc::new(AtomicBool::new(true));
        let has_first_frame = Arc::new(AtomicBool::new(false));
        let speed_multiplier = Arc::new(AtomicU32::new(100)); // 1.0 = 100

        let img_clone = current_image.clone();
        let running_clone = is_running.clone();
        let first_frame_clone = has_first_frame.clone();
        let speed_clone = speed_multiplier.clone();
        let path_string = path.to_string();

        let thread = std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            if let Err(e) = MFStartup(MF_VERSION, 0) {
                crate::core::logger::log(&format!("Thread MFStartup failed: {:?}", e));
                return;
            }

            let path_wide_thread: Vec<u16> = OsStr::new(&path_string)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let url = PCWSTR::from_raw(path_wide_thread.as_ptr());

            use windows::Win32::Media::MediaFoundation::{
                MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, MFCreateAttributes,
            };
            let mut attributes = None;
            if let Err(e) = MFCreateAttributes(&mut attributes, 1) {
                log::error!("MFCreateAttributes failed: {:?}", e);
                return;
            }
            let attributes = attributes.unwrap();
            let _ = attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1);

            log::info!("Thread Creating SourceReaderFromURL");
            let reader = match MFCreateSourceReaderFromURL(url, Some(&attributes)) {
                Ok(r) => r,
                Err(e) => {
                    log::error!("MFCreateSourceReaderFromURL failed: {:?}", e);
                    return;
                }
            };

            let mut width = 0;
            let mut height = 0;

            if let Ok(native_type) =
                reader.GetNativeMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, 0)
            {
                if let Ok(size) = native_type
                    .cast::<IMFAttributes>()
                    .and_then(|attr| attr.GetUINT64(&MF_MT_FRAME_SIZE))
                {
                    width = (size >> 32) as u32;
                    height = (size & 0xFFFFFFFF) as u32;
                }
            }

            let media_type = match MFCreateMediaType() {
                Ok(mt) => mt,
                Err(e) => {
                    log::error!("MFCreateMediaType failed: {:?}", e);
                    return;
                }
            };
            let _ = media_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video);
            let _ = media_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32);

            if let Err(e) = reader.SetCurrentMediaType(
                MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                None,
                &media_type,
            ) {
                log::error!("Thread SetCurrentMediaType failed: {:?}", e);
                return;
            }

            // Fallback if native type failed
            if width == 0 || height == 0 {
                width = 1920;
                height = 1080;
            }

            *img_clone.lock().unwrap() = DynamicImage::new_rgba8(width, height);
            log::info!("Thread Video setup done: {}x{}", width, height);

            let mut local_image = DynamicImage::new_rgba8(width, height);

            while running_clone.load(Ordering::Relaxed) {
                let mut stream_index = 0;
                let mut flags = 0;
                let mut timestamp = 0;
                let mut sample_opt = None;

                let result = reader.ReadSample(
                    MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                    0,
                    Some(&mut stream_index),
                    Some(&mut flags),
                    Some(&mut timestamp),
                    Some(&mut sample_opt),
                );

                if result.is_err() {
                    log::error!("Thread ReadSample error: {:?}", result.err());
                    break;
                }

                if (flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 {
                    let position = windows::core::PROPVARIANT::from(0i64);
                    let _ = reader.SetCurrentPosition(&windows::core::GUID::zeroed(), &position);
                    continue;
                }

                let mut decoded = false;
                if let Some(sample) = sample_opt {
                    if let Ok(buffer) = sample.ConvertToContiguousBuffer() {
                        let mut data_ptr = std::ptr::null_mut();
                        let mut current_length = 0;
                        if buffer
                            .Lock(&mut data_ptr, None, Some(&mut current_length))
                            .is_ok()
                        {
                            let slice =
                                std::slice::from_raw_parts(data_ptr, current_length as usize);
                            let expected_len = width as usize * height as usize * 4;

                            if slice.len() >= expected_len {
                                if let Some(rgba) = local_image.as_mut_rgba8() {
                                    let out_data = rgba.as_mut();
                                    for i in (0..expected_len).step_by(4) {
                                        out_data[i] = slice[i + 2];
                                        out_data[i + 1] = slice[i + 1];
                                        out_data[i + 2] = slice[i];
                                        out_data[i + 3] = 255;
                                    }
                                }
                                decoded = true;
                            } else {
                                log::warn!(
                                    "Thread Warning: Slice len {} is smaller than expected {}",
                                    slice.len(),
                                    expected_len
                                );
                            }
                            let _ = buffer.Unlock();
                        }
                    }
                }

                if decoded {
                    *img_clone.lock().unwrap() = local_image.clone();
                    first_frame_clone.store(true, Ordering::Relaxed);
                    let speed_val = speed_clone.load(Ordering::Relaxed) as f32 / 100.0;
                    let delay = (33.0 / speed_val.max(0.1)) as u64;
                    std::thread::sleep(Duration::from_millis(delay));
                } else {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            log::info!("Video decode thread exiting");
        });

        Ok(Self {
            current_image,
            speed_multiplier,
            is_running,
            has_first_frame,
            _thread: Some(thread),
            local_copy: DynamicImage::new_rgba8(1920, 1080),
        })
    }

    pub fn set_speed(&mut self, speed: f32) {
        let val = (speed.max(0.1) * 100.0) as u32;
        self.speed_multiplier.store(val, Ordering::Relaxed);
    }

    pub fn get_current_image(&mut self) -> Option<&DynamicImage> {
        if !self.has_first_frame.load(Ordering::Relaxed) {
            return None;
        }
        if let Ok(guard) = self.current_image.lock() {
            self.local_copy = guard.clone();
        }
        Some(&self.local_copy)
    }
}
