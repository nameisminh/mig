//! mig Camera: the media source behind mig's Windows 11 virtual camera.
//!
//! mig registers this DLL as an in-process COM server (machine-wide, see `src/vcam.rs` in mig)
//! and asks Windows for a virtual camera with `MFCreateVirtualCamera`, naming this CLSID. When
//! an app (Meet, Zoom, Discord, the Camera app) opens "mig Camera", Windows' Frame Server loads
//! the DLL, makes an `Activator` and asks it for the media source. The source has one stream:
//! NV12, 1280 x 720, 30 frames a second, made from the frames mig writes to shared memory
//! (`proto.rs`); while mig is not feeding, a placeholder frame.
//!
//! The objects follow Media Foundation's rules for a capture source: a live source whose
//! stream describes itself as a video capture pin (Frame Server shares it between apps), which
//! answers sample requests one by one and paces them to 30 a second.

#![allow(non_snake_case)]
// the linker would like DllGetClassObject marked PRIVATE (a .def detail): harmless
#![allow(linker_messages)]

pub mod proto;

use std::ffi::c_void;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::*;
use windows::Win32::Media::KernelStreaming::{
    IKsControl, IKsControl_Impl, KSIDENTIFIER, PINNAME_VIDEO_CAPTURE,
};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};
use windows::Win32::System::Memory::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::core::*;

pub const CLSID_MIG_CAMERA: GUID = GUID::from_u128(proto::CLSID);

/// COM objects are used from many threads; Media Foundation's are free-threaded.
struct Mt<T>(T);
unsafe impl<T> Send for Mt<T> {}
unsafe impl<T> Sync for Mt<T> {}
impl<T> std::ops::Deref for Mt<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

fn now_ms() -> u64 {
    unsafe { GetTickCount64() }
}

// ---------------------------------------------------------------- DLL entry points

#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    unsafe {
        if ppv.is_null() || rclsid.is_null() {
            return E_POINTER;
        }
        *ppv = std::ptr::null_mut();
        if *rclsid != CLSID_MIG_CAMERA {
            return CLASS_E_CLASSNOTAVAILABLE;
        }
        let f: IClassFactory = Factory.into();
        f.query(riid, ppv)
    }
}

/// Frame Server keeps the DLL while it runs; never unloading is the safe answer.
#[unsafe(no_mangle)]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE
}

#[implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<IUnknown>,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> Result<()> {
        if ppv.is_null() {
            return Err(E_POINTER.into());
        }
        unsafe { *ppv = std::ptr::null_mut() };
        if !outer.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let act: IMFActivate = Activator::new()?.into();
        unsafe { act.query(riid, ppv).ok() }
    }

    fn LockServer(&self, _lock: BOOL) -> Result<()> {
        Ok(())
    }
}

// ---------------------------------------------------------------- the activator

/// What Frame Server makes from the CLSID: attributes of its own, and the source on demand.
#[implement(IMFActivate)]
struct Activator {
    attrs: Mt<IMFAttributes>,
    source: Mutex<Option<Mt<IMFMediaSource>>>,
}

fn new_attrs(n: u32) -> Result<IMFAttributes> {
    let mut a = None;
    unsafe { MFCreateAttributes(&mut a, n)? };
    a.ok_or_else(|| E_OUTOFMEMORY.into())
}

impl Activator {
    fn new() -> Result<Self> {
        Ok(Activator {
            attrs: Mt(new_attrs(1)?),
            source: Mutex::new(None),
        })
    }
}

impl IMFActivate_Impl for Activator_Impl {
    fn ActivateObject(&self, riid: *const GUID, ppv: *mut *mut c_void) -> Result<()> {
        let mut s = self.source.lock().unwrap();
        if s.is_none() {
            let src = Source::create(&self.attrs)?;
            *s = Some(Mt(src));
        }
        unsafe { s.as_ref().unwrap().query(riid, ppv).ok() }
    }

    fn ShutdownObject(&self) -> Result<()> {
        if let Some(s) = self.source.lock().unwrap().take() {
            let _ = unsafe { s.Shutdown() };
        }
        Ok(())
    }

    fn DetachObject(&self) -> Result<()> {
        self.source.lock().unwrap().take();
        Ok(())
    }
}

/// IMFAttributes, passed on to an attribute store.
macro_rules! delegate_attributes {
    ($ty:ty, $($field:ident).+) => {
        impl IMFAttributes_Impl for $ty {
            fn GetItem(&self, k: *const GUID, v: *mut PROPVARIANT) -> Result<()> {
                unsafe { self.$($field).+.GetItem(k, (!v.is_null()).then_some(v)) }
            }
            fn GetItemType(&self, k: *const GUID) -> Result<MF_ATTRIBUTE_TYPE> {
                unsafe { self.$($field).+.GetItemType(k) }
            }
            fn CompareItem(&self, k: *const GUID, v: *const PROPVARIANT) -> Result<BOOL> {
                unsafe { self.$($field).+.CompareItem(k, v) }
            }
            fn Compare(&self, theirs: Ref<IMFAttributes>, t: MF_ATTRIBUTES_MATCH_TYPE) -> Result<BOOL> {
                unsafe { self.$($field).+.Compare(theirs.as_ref(), t) }
            }
            fn GetUINT32(&self, k: *const GUID) -> Result<u32> {
                unsafe { self.$($field).+.GetUINT32(k) }
            }
            fn GetUINT64(&self, k: *const GUID) -> Result<u64> {
                unsafe { self.$($field).+.GetUINT64(k) }
            }
            fn GetDouble(&self, k: *const GUID) -> Result<f64> {
                unsafe { self.$($field).+.GetDouble(k) }
            }
            fn GetGUID(&self, k: *const GUID) -> Result<GUID> {
                unsafe { self.$($field).+.GetGUID(k) }
            }
            fn GetStringLength(&self, k: *const GUID) -> Result<u32> {
                unsafe { self.$($field).+.GetStringLength(k) }
            }
            fn GetString(&self, k: *const GUID, s: PWSTR, cch: u32, len: *mut u32) -> Result<()> {
                if s.is_null() {
                    return Err(E_POINTER.into());
                }
                unsafe { self.$($field).+.GetString(k, std::slice::from_raw_parts_mut(s.0, cch as usize), (!len.is_null()).then_some(len)) }
            }
            fn GetAllocatedString(&self, k: *const GUID, s: *mut PWSTR, len: *mut u32) -> Result<()> {
                unsafe { self.$($field).+.GetAllocatedString(k, s, len) }
            }
            fn GetBlobSize(&self, k: *const GUID) -> Result<u32> {
                unsafe { self.$($field).+.GetBlobSize(k) }
            }
            fn GetBlob(&self, k: *const GUID, b: *mut u8, cb: u32, size: *mut u32) -> Result<()> {
                if b.is_null() {
                    return Err(E_POINTER.into());
                }
                unsafe { self.$($field).+.GetBlob(k, std::slice::from_raw_parts_mut(b, cb as usize), (!size.is_null()).then_some(size)) }
            }
            fn GetAllocatedBlob(&self, k: *const GUID, b: *mut *mut u8, size: *mut u32) -> Result<()> {
                unsafe { self.$($field).+.GetAllocatedBlob(k, b, size) }
            }
            fn GetUnknown(&self, k: *const GUID, riid: *const GUID, ppv: *mut *mut c_void) -> Result<()> {
                let a: &IMFAttributes = &self.$($field).+;
                unsafe { (Interface::vtable(a).GetUnknown)(Interface::as_raw(a), k, riid, ppv).ok() }
            }
            fn SetItem(&self, k: *const GUID, v: *const PROPVARIANT) -> Result<()> {
                unsafe { self.$($field).+.SetItem(k, v) }
            }
            fn DeleteItem(&self, k: *const GUID) -> Result<()> {
                unsafe { self.$($field).+.DeleteItem(k) }
            }
            fn DeleteAllItems(&self) -> Result<()> {
                unsafe { self.$($field).+.DeleteAllItems() }
            }
            fn SetUINT32(&self, k: *const GUID, v: u32) -> Result<()> {
                unsafe { self.$($field).+.SetUINT32(k, v) }
            }
            fn SetUINT64(&self, k: *const GUID, v: u64) -> Result<()> {
                unsafe { self.$($field).+.SetUINT64(k, v) }
            }
            fn SetDouble(&self, k: *const GUID, v: f64) -> Result<()> {
                unsafe { self.$($field).+.SetDouble(k, v) }
            }
            fn SetGUID(&self, k: *const GUID, v: *const GUID) -> Result<()> {
                unsafe { self.$($field).+.SetGUID(k, v) }
            }
            fn SetString(&self, k: *const GUID, v: &PCWSTR) -> Result<()> {
                unsafe { self.$($field).+.SetString(k, *v) }
            }
            fn SetBlob(&self, k: *const GUID, b: *const u8, cb: u32) -> Result<()> {
                let s = if b.is_null() { &[][..] } else { unsafe { std::slice::from_raw_parts(b, cb as usize) } };
                unsafe { self.$($field).+.SetBlob(k, s) }
            }
            fn SetUnknown(&self, k: *const GUID, u: Ref<IUnknown>) -> Result<()> {
                unsafe { self.$($field).+.SetUnknown(k, u.as_ref()) }
            }
            fn LockStore(&self) -> Result<()> {
                unsafe { self.$($field).+.LockStore() }
            }
            fn UnlockStore(&self) -> Result<()> {
                unsafe { self.$($field).+.UnlockStore() }
            }
            fn GetCount(&self) -> Result<u32> {
                unsafe { self.$($field).+.GetCount() }
            }
            fn GetItemByIndex(&self, i: u32, k: *mut GUID, v: *mut PROPVARIANT) -> Result<()> {
                unsafe { self.$($field).+.GetItemByIndex(i, k, (!v.is_null()).then_some(v)) }
            }
            fn CopyAllItems(&self, dest: Ref<IMFAttributes>) -> Result<()> {
                unsafe { self.$($field).+.CopyAllItems(dest.as_ref()) }
            }
        }
    };
}

delegate_attributes!(Activator_Impl, attrs);

// ---------------------------------------------------------------- the source

fn media_type() -> Result<IMFMediaType> {
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
        t.SetUINT64(
            &MF_MT_FRAME_SIZE,
            ((proto::OUT_W as u64) << 32) | proto::OUT_H as u64,
        )?;
        t.SetUINT64(&MF_MT_FRAME_RATE, ((proto::FPS as u64) << 32) | 1)?;
        t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1)?;
        t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        t.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?;
        t.SetUINT32(&MF_MT_FIXED_SIZE_SAMPLES, 1)?;
        t.SetUINT32(&MF_MT_DEFAULT_STRIDE, proto::OUT_W)?;
        t.SetUINT32(&MF_MT_SAMPLE_SIZE, proto::NV12_SIZE as u32)?;
        t.SetUINT32(&MF_MT_AVG_BITRATE, proto::NV12_SIZE as u32 * 8 * proto::FPS)?;
        Ok(t)
    }
}

/// Marks a stream (its descriptor, its attributes) as a shareable color capture pin.
fn mark_capture_stream(a: &IMFAttributes) -> Result<()> {
    unsafe {
        a.SetGUID(&MF_DEVICESTREAM_STREAM_CATEGORY, &PINNAME_VIDEO_CAPTURE)?;
        a.SetUINT32(&MF_DEVICESTREAM_STREAM_ID, 0)?;
        a.SetUINT32(&MF_DEVICESTREAM_FRAMESERVER_SHARED, 1)?;
        a.SetUINT32(
            &MF_DEVICESTREAM_ATTRIBUTE_FRAMESOURCE_TYPES,
            MFFrameSourceTypes_Color.0 as u32,
        )?;
        Ok(())
    }
}

struct SourceState {
    queue: Option<Mt<IMFMediaEventQueue>>,
    attrs: Mt<IMFAttributes>,
    pd: Mt<IMFPresentationDescriptor>,
    stream: Option<windows_core::ComObject<Stream>>,
    started: bool,
}

#[implement(IMFMediaSourceEx, IMFGetService, IKsControl)]
struct Source {
    st: Mutex<SourceState>,
}

impl Source {
    fn create(activate_attrs: &IMFAttributes) -> Result<IMFMediaSource> {
        unsafe {
            let attrs = new_attrs(4)?;
            // whatever Frame Server told the activator, the source can see too
            let _ = activate_attrs.CopyAllItems(&attrs);
            let mt = media_type()?;
            let sd = MFCreateStreamDescriptor(0, &[Some(mt.clone())])?;
            sd.GetMediaTypeHandler()?.SetCurrentMediaType(&mt)?;
            mark_capture_stream(&sd.cast()?)?;
            let pd = MFCreatePresentationDescriptor(Some(&[Some(sd.clone())]))?;
            pd.SelectStream(0)?;
            let src = windows_core::ComObject::new(Source {
                st: Mutex::new(SourceState {
                    queue: Some(Mt(MFCreateEventQueue()?)),
                    attrs: Mt(attrs),
                    pd: Mt(pd),
                    stream: None,
                    started: false,
                }),
            });
            let me: IMFMediaSource = src.to_interface::<IMFMediaSourceEx>().cast()?;
            let stream = Stream::create(me.clone(), sd, mt)?;
            src.st.lock().unwrap().stream = Some(stream);
            Ok(me)
        }
    }

    fn queue(&self) -> Result<IMFMediaEventQueue> {
        match &self.st.lock().unwrap().queue {
            Some(q) => Ok(q.0.clone()),
            None => Err(MF_E_SHUTDOWN.into()),
        }
    }
}

impl IMFMediaEventGenerator_Impl for Source_Impl {
    fn GetEvent(&self, flags: MEDIA_EVENT_GENERATOR_GET_EVENT_FLAGS) -> Result<IMFMediaEvent> {
        let q = self.queue()?;
        unsafe { q.GetEvent(flags.0) }
    }
    fn BeginGetEvent(&self, cb: Ref<IMFAsyncCallback>, state: Ref<IUnknown>) -> Result<()> {
        let q = self.queue()?;
        unsafe { q.BeginGetEvent(cb.as_ref(), state.as_ref()) }
    }
    fn EndGetEvent(&self, r: Ref<IMFAsyncResult>) -> Result<IMFMediaEvent> {
        let q = self.queue()?;
        unsafe { q.EndGetEvent(r.as_ref()) }
    }
    fn QueueEvent(
        &self,
        met: u32,
        ext: *const GUID,
        hr: HRESULT,
        v: *const PROPVARIANT,
    ) -> Result<()> {
        let q = self.queue()?;
        unsafe { q.QueueEventParamVar(met, ext, hr, v) }
    }
}

impl IMFMediaSource_Impl for Source_Impl {
    fn GetCharacteristics(&self) -> Result<u32> {
        self.queue()?;
        Ok(MFMEDIASOURCE_IS_LIVE.0 as u32)
    }

    fn CreatePresentationDescriptor(&self) -> Result<IMFPresentationDescriptor> {
        let st = self.st.lock().unwrap();
        if st.queue.is_none() {
            return Err(MF_E_SHUTDOWN.into());
        }
        unsafe { st.pd.Clone() }
    }

    fn Start(
        &self,
        pd: Ref<IMFPresentationDescriptor>,
        time_format: *const GUID,
        start: *const PROPVARIANT,
    ) -> Result<()> {
        if pd.is_null() {
            return Err(E_INVALIDARG.into());
        }
        if !time_format.is_null() && unsafe { *time_format } != GUID::zeroed() {
            return Err(MF_E_UNSUPPORTED_TIME_FORMAT.into());
        }
        let (q, stream, again) = {
            let mut st = self.st.lock().unwrap();
            let Some(q) = st.queue.as_ref().map(|q| q.0.clone()) else {
                return Err(MF_E_SHUTDOWN.into());
            };
            let stream = st.stream.clone().ok_or(MF_E_SHUTDOWN)?;
            let again = std::mem::replace(&mut st.started, true);
            (q, stream, again)
        };
        // our only stream must be the one selected
        let mut selected = BOOL(0);
        let mut sd = None;
        unsafe {
            pd.unwrap()
                .GetStreamDescriptorByIndex(0, &mut selected, &mut sd)?
        };
        if !selected.as_bool() {
            return Err(MF_E_INVALIDREQUEST.into());
        }
        unsafe {
            let unk: IUnknown = stream.to_interface();
            q.QueueEventParamUnk(
                if again {
                    MEUpdatedStream.0 as u32
                } else {
                    MENewStream.0 as u32
                },
                &GUID::zeroed(),
                S_OK,
                &unk,
            )?;
            stream.start(start)?;
            q.QueueEventParamVar(MESourceStarted.0 as u32, &GUID::zeroed(), S_OK, start)
        }
    }

    fn Stop(&self) -> Result<()> {
        let q = self.queue()?;
        let stream = self.st.lock().unwrap().stream.clone();
        if let Some(s) = stream {
            s.stop()?;
        }
        unsafe {
            q.QueueEventParamVar(
                MESourceStopped.0 as u32,
                &GUID::zeroed(),
                S_OK,
                std::ptr::null(),
            )
        }
    }

    fn Pause(&self) -> Result<()> {
        Err(MF_E_INVALID_STATE_TRANSITION.into())
    }

    fn Shutdown(&self) -> Result<()> {
        let (q, stream) = {
            let mut st = self.st.lock().unwrap();
            (st.queue.take(), st.stream.take())
        };
        if let Some(s) = stream {
            s.shutdown();
        }
        if let Some(q) = q {
            let _ = unsafe { q.Shutdown() };
        }
        Ok(())
    }
}

impl IMFMediaSourceEx_Impl for Source_Impl {
    fn GetSourceAttributes(&self) -> Result<IMFAttributes> {
        let st = self.st.lock().unwrap();
        if st.queue.is_none() {
            return Err(MF_E_SHUTDOWN.into());
        }
        Ok(st.attrs.0.clone())
    }

    fn GetStreamAttributes(&self, id: u32) -> Result<IMFAttributes> {
        let st = self.st.lock().unwrap();
        match (&st.stream, id) {
            (Some(s), 0) => Ok(s.attrs.0.clone()),
            (None, _) => Err(MF_E_SHUTDOWN.into()),
            _ => Err(MF_E_INVALIDSTREAMNUMBER.into()),
        }
    }

    /// Frames are made in system memory; Direct3D is not needed.
    fn SetD3DManager(&self, _manager: Ref<IUnknown>) -> Result<()> {
        Ok(())
    }
}

impl IMFGetService_Impl for Source_Impl {
    fn GetService(
        &self,
        _service: *const GUID,
        _riid: *const GUID,
        _ppv: *mut *mut c_void,
    ) -> Result<()> {
        Err(MF_E_UNSUPPORTED_SERVICE.into())
    }
}

/// No camera controls (exposure, zoom…): every property set is unknown.
macro_rules! no_ks_control {
    ($ty:ty) => {
        impl IKsControl_Impl for $ty {
            fn KsProperty(
                &self,
                _p: *const KSIDENTIFIER,
                _pl: u32,
                _d: *mut c_void,
                _dl: u32,
                _r: *mut u32,
            ) -> Result<()> {
                Err(ERROR_SET_NOT_FOUND.to_hresult().into())
            }
            fn KsMethod(
                &self,
                _p: *const KSIDENTIFIER,
                _pl: u32,
                _d: *mut c_void,
                _dl: u32,
                _r: *mut u32,
            ) -> Result<()> {
                Err(ERROR_SET_NOT_FOUND.to_hresult().into())
            }
            fn KsEvent(
                &self,
                _p: *const KSIDENTIFIER,
                _pl: u32,
                _d: *mut c_void,
                _dl: u32,
                _r: *mut u32,
            ) -> Result<()> {
                Err(ERROR_SET_NOT_FOUND.to_hresult().into())
            }
        }
    };
}

no_ks_control!(Source_Impl);

// ---------------------------------------------------------------- the stream

struct StreamState {
    queue: Option<Mt<IMFMediaEventQueue>>,
    source: Option<Mt<IMFMediaSource>>,
    state: MF_STREAM_STATE,
    allocator: Option<Mt<IMFVideoSampleAllocator>>,
    /// when the last frame went out (for pacing)
    last: Option<Instant>,
}

#[implement(IMFMediaStream2, IKsControl)]
struct Stream {
    st: Mutex<StreamState>,
    sd: Mt<IMFStreamDescriptor>,
    mt: Mt<IMFMediaType>,
    attrs: Mt<IMFAttributes>,
    feed: Mutex<Feed>,
}

impl Stream {
    fn create(
        source: IMFMediaSource,
        sd: IMFStreamDescriptor,
        mt: IMFMediaType,
    ) -> Result<windows_core::ComObject<Stream>> {
        let attrs = new_attrs(4)?;
        mark_capture_stream(&attrs)?;
        Ok(windows_core::ComObject::new(Stream {
            st: Mutex::new(StreamState {
                queue: Some(Mt(unsafe { MFCreateEventQueue()? })),
                source: Some(Mt(source)),
                state: MF_STREAM_STATE_STOPPED,
                allocator: None,
                last: None,
            }),
            sd: Mt(sd),
            mt: Mt(mt),
            attrs: Mt(attrs),
            feed: Mutex::new(Feed::new()),
        }))
    }

    fn queue(&self) -> Result<IMFMediaEventQueue> {
        match &self.st.lock().unwrap().queue {
            Some(q) => Ok(q.0.clone()),
            None => Err(MF_E_SHUTDOWN.into()),
        }
    }

    fn start(&self, at: *const PROPVARIANT) -> Result<()> {
        let q = self.queue()?;
        self.st.lock().unwrap().state = MF_STREAM_STATE_RUNNING;
        unsafe { q.QueueEventParamVar(MEStreamStarted.0 as u32, &GUID::zeroed(), S_OK, at) }
    }

    fn stop(&self) -> Result<()> {
        let q = self.queue()?;
        self.st.lock().unwrap().state = MF_STREAM_STATE_STOPPED;
        unsafe {
            q.QueueEventParamVar(
                MEStreamStopped.0 as u32,
                &GUID::zeroed(),
                S_OK,
                std::ptr::null(),
            )
        }
    }

    fn shutdown(&self) {
        let mut st = self.st.lock().unwrap();
        if let Some(q) = st.queue.take() {
            let _ = unsafe { q.Shutdown() };
        }
        if let Some(a) = st.allocator.take() {
            let _ = unsafe { a.UninitializeSampleAllocator() };
        }
        st.source = None;
    }

    /// A sample with the newest frame in it.
    fn make_sample(&self) -> Result<IMFSample> {
        let sample = {
            let mut st = self.st.lock().unwrap();
            if st.allocator.is_none() {
                st.allocator = unsafe { new_allocator(&self.mt) }.ok().map(Mt);
            }
            st.allocator
                .as_ref()
                .and_then(|a| unsafe { a.AllocateSample() }.ok())
        };
        let mut feed = self.feed.lock().unwrap();
        let nv12 = feed.frame();
        unsafe {
            let sample = match sample {
                Some(s) => s,
                None => {
                    // no allocator (or all its samples out): a plain buffer will do
                    let s = MFCreateSample()?;
                    s.AddBuffer(&MFCreateMemoryBuffer(proto::NV12_SIZE as u32)?)?;
                    s
                }
            };
            let buf = sample.GetBufferByIndex(0)?;
            write_nv12(&buf, nv12)?;
            sample.SetSampleTime(MFGetSystemTime())?;
            sample.SetSampleDuration(10_000_000 / proto::FPS as i64)?;
            Ok(sample)
        }
    }
}

unsafe fn new_allocator(mt: &IMFMediaType) -> Result<IMFVideoSampleAllocator> {
    unsafe {
        let mut p = std::ptr::null_mut();
        MFCreateVideoSampleAllocatorEx(&IMFVideoSampleAllocator::IID, &mut p)?;
        let a = IMFVideoSampleAllocator::from_raw(p);
        a.InitializeSampleAllocator(10, mt)?;
        Ok(a)
    }
}

/// Copy a packed NV12 frame into a media buffer, row by row when it has a pitch of its own.
unsafe fn write_nv12(buf: &IMFMediaBuffer, nv12: &[u8]) -> Result<()> {
    let (w, h) = (proto::OUT_W as usize, proto::OUT_H as usize);
    unsafe {
        if let Ok(b2) = buf.cast::<IMF2DBuffer2>() {
            let (mut scan0, mut pitch, mut start, mut len) =
                (std::ptr::null_mut(), 0i32, std::ptr::null_mut(), 0u32);
            b2.Lock2DSize(
                MF2DBuffer_LockFlags_Write,
                &mut scan0,
                &mut pitch,
                &mut start,
                &mut len,
            )?;
            // Y rows, then the UV rows right after them, both with the buffer's pitch
            if pitch > 0 && (pitch as usize) >= w && len as usize >= pitch as usize * (h + h / 2) {
                for r in 0..h + h / 2 {
                    std::ptr::copy_nonoverlapping(
                        nv12.as_ptr().add(r * w),
                        scan0.add(r * pitch as usize),
                        w,
                    );
                }
            }
            b2.Unlock2D()?;
            return Ok(());
        }
        let mut p = std::ptr::null_mut();
        let mut max = 0u32;
        buf.Lock(&mut p, Some(&mut max), None)?;
        let n = nv12.len().min(max as usize);
        std::ptr::copy_nonoverlapping(nv12.as_ptr(), p, n);
        buf.Unlock()?;
        buf.SetCurrentLength(n as u32)
    }
}

impl IMFMediaEventGenerator_Impl for Stream_Impl {
    fn GetEvent(&self, flags: MEDIA_EVENT_GENERATOR_GET_EVENT_FLAGS) -> Result<IMFMediaEvent> {
        let q = self.queue()?;
        unsafe { q.GetEvent(flags.0) }
    }
    fn BeginGetEvent(&self, cb: Ref<IMFAsyncCallback>, state: Ref<IUnknown>) -> Result<()> {
        let q = self.queue()?;
        unsafe { q.BeginGetEvent(cb.as_ref(), state.as_ref()) }
    }
    fn EndGetEvent(&self, r: Ref<IMFAsyncResult>) -> Result<IMFMediaEvent> {
        let q = self.queue()?;
        unsafe { q.EndGetEvent(r.as_ref()) }
    }
    fn QueueEvent(
        &self,
        met: u32,
        ext: *const GUID,
        hr: HRESULT,
        v: *const PROPVARIANT,
    ) -> Result<()> {
        let q = self.queue()?;
        unsafe { q.QueueEventParamVar(met, ext, hr, v) }
    }
}

impl IMFMediaStream_Impl for Stream_Impl {
    fn GetMediaSource(&self) -> Result<IMFMediaSource> {
        match &self.st.lock().unwrap().source {
            Some(s) => Ok(s.0.clone()),
            None => Err(MF_E_SHUTDOWN.into()),
        }
    }

    fn GetStreamDescriptor(&self) -> Result<IMFStreamDescriptor> {
        self.queue()?;
        Ok(self.sd.0.clone())
    }

    fn RequestSample(&self, token: Ref<IUnknown>) -> Result<()> {
        let q = self.queue()?;
        // at most 30 frames a second
        let wait = {
            let st = self.st.lock().unwrap();
            if st.state != MF_STREAM_STATE_RUNNING {
                return Err(MF_E_MEDIA_SOURCE_WRONGSTATE.into());
            }
            let frame = Duration::from_micros(1_000_000 / proto::FPS as u64);
            st.last
                .map(|t| frame.saturating_sub(t.elapsed()))
                .unwrap_or_default()
        };
        if !wait.is_zero() {
            std::thread::sleep(wait);
        }
        let sample = self.make_sample()?;
        self.st.lock().unwrap().last = Some(Instant::now());
        unsafe {
            if let Some(t) = token.as_ref() {
                sample.SetUnknown(&MFSampleExtension_Token, t)?;
            }
            q.QueueEventParamUnk(MEMediaSample.0 as u32, &GUID::zeroed(), S_OK, &sample)
        }
    }
}

impl IMFMediaStream2_Impl for Stream_Impl {
    fn SetStreamState(&self, value: MF_STREAM_STATE) -> Result<()> {
        let now = self.st.lock().unwrap().state;
        if now == value {
            return Ok(());
        }
        match value {
            MF_STREAM_STATE_RUNNING => self.start(std::ptr::null()),
            MF_STREAM_STATE_STOPPED => self.stop(),
            _ => Err(MF_E_INVALID_STATE_TRANSITION.into()),
        }
    }

    fn GetStreamState(&self) -> Result<MF_STREAM_STATE> {
        Ok(self.st.lock().unwrap().state)
    }
}

no_ks_control!(Stream_Impl);

// ---------------------------------------------------------------- frames from mig

/// The shared block, and the last frame made into NV12.
struct Feed {
    map: Option<Mt<(HANDLE, proto::Shared)>>,
    tried: Option<Instant>,
    rgba: Vec<u8>,
    nv12: Vec<u8>,
    /// the sequence number of the frame in `nv12` (0: the placeholder)
    seq: u32,
}

impl Feed {
    fn new() -> Self {
        let mut nv12 = vec![0u8; proto::NV12_SIZE];
        proto::placeholder(&mut nv12);
        Feed {
            map: None,
            tried: None,
            rgba: Vec::new(),
            nv12,
            seq: 0,
        }
    }

    /// The frame to send now: mig's newest, or the placeholder when mig went quiet.
    fn frame(&mut self) -> &[u8] {
        if self.map.is_none()
            && self
                .tried
                .is_none_or(|t| t.elapsed() > Duration::from_secs(1))
        {
            self.tried = Some(Instant::now());
            self.map = open_shared();
        }
        let now = now_ms();
        if let Some(Mt((_, s))) = &self.map {
            s.touch_reader(now);
            let fresh = now.saturating_sub(s.writer_ms()) < proto::STALE_MS;
            let seq = s.seq();
            if fresh && seq != self.seq && seq & 1 == 0 {
                if let Some(f) = s.read(&mut self.rgba) {
                    proto::to_nv12(&self.rgba, f.w, f.h, f.flags, &mut self.nv12);
                    self.seq = f.seq;
                }
            } else if !fresh && self.seq != 0 {
                proto::placeholder(&mut self.nv12);
                self.seq = 0;
            }
        }
        &self.nv12
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        if let Some(Mt((h, s))) = self.map.take() {
            unsafe {
                let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                    Value: s.base() as *mut c_void,
                });
                let _ = CloseHandle(h);
            }
        }
    }
}

/// Make the shared block (Frame Server may: it runs as a service) where everyone, mig
/// included, may open it; or open it when it is already there.
fn open_shared() -> Option<Mt<(HANDLE, proto::Shared)>> {
    unsafe {
        let name = HSTRING::from(proto::MAP_NAME);
        // full access for everyone; a low integrity label so any app's mig can write
        let mut sd = PSECURITY_DESCRIPTOR::default();
        let have_sd = ConvertStringSecurityDescriptorToSecurityDescriptorW(
            w!("D:(A;;GA;;;WD)(A;;GA;;;SY)S:(ML;;NW;;;LW)"),
            SDDL_REVISION_1,
            &mut sd,
            None,
        )
        .is_ok();
        let sa = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd.0,
            bInheritHandle: false.into(),
        };
        let h = CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            have_sd.then_some(&sa as *const _),
            PAGE_READWRITE,
            0,
            proto::MAP_SIZE as u32,
            &name,
        )
        .or_else(|_| OpenFileMappingW(FILE_MAP_ALL_ACCESS.0, false, &name));
        if have_sd {
            let _ = LocalFree(Some(HLOCAL(sd.0)));
        }
        let h = h.ok()?;
        let view = MapViewOfFile(h, FILE_MAP_ALL_ACCESS, 0, 0, proto::MAP_SIZE);
        if view.Value.is_null() {
            let _ = CloseHandle(h);
            return None;
        }
        Some(Mt((h, proto::Shared::new(view.Value as *mut u8))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

    fn next_event(g: &IMFMediaEventGenerator) -> (u32, PROPVARIANT) {
        unsafe {
            let e = g
                .GetEvent(MEDIA_EVENT_GENERATOR_GET_EVENT_FLAGS(0))
                .unwrap();
            assert!(e.GetStatus().unwrap().is_ok());
            (e.GetType().unwrap(), e.GetValue().unwrap())
        }
    }

    /// The whole path Frame Server takes, in this process: class factory, activator, source,
    /// start, one sample (the placeholder: mig is not feeding), stop, shut down.
    #[test]
    fn the_source_hands_out_a_frame() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_FULL).unwrap();
            let mut p = std::ptr::null_mut();
            DllGetClassObject(&CLSID_MIG_CAMERA, &IClassFactory::IID, &mut p)
                .ok()
                .unwrap();
            let f = IClassFactory::from_raw(p);
            let act: IMFActivate = f.CreateInstance(None).unwrap();
            let src: IMFMediaSource = act.ActivateObject().unwrap();
            let ex: IMFMediaSourceEx = src.cast().unwrap();
            let sa = ex.GetStreamAttributes(0).unwrap();
            assert_eq!(
                sa.GetGUID(&MF_DEVICESTREAM_STREAM_CATEGORY).unwrap(),
                PINNAME_VIDEO_CAPTURE
            );
            assert_eq!(
                src.GetCharacteristics().unwrap(),
                MFMEDIASOURCE_IS_LIVE.0 as u32
            );

            let pd = src.CreatePresentationDescriptor().unwrap();
            let mut sel = BOOL(0);
            let mut sd = None;
            pd.GetStreamDescriptorByIndex(0, &mut sel, &mut sd).unwrap();
            let t = sd
                .unwrap()
                .GetMediaTypeHandler()
                .unwrap()
                .GetCurrentMediaType()
                .unwrap();
            assert_eq!(t.GetGUID(&MF_MT_SUBTYPE).unwrap(), MFVideoFormat_NV12);
            assert_eq!(
                t.GetUINT64(&MF_MT_FRAME_SIZE).unwrap(),
                (1280u64 << 32) | 720
            );

            src.Start(&pd, &GUID::zeroed(), &PROPVARIANT::default())
                .unwrap();
            let sg: IMFMediaEventGenerator = src.cast().unwrap();
            let (ty, v) = next_event(&sg);
            assert_eq!(ty, MENewStream.0 as u32);
            let stream: IMFMediaStream = IUnknown::try_from(&v).unwrap().cast().unwrap();
            assert_eq!(next_event(&sg).0, MESourceStarted.0 as u32);

            let tg: IMFMediaEventGenerator = stream.cast().unwrap();
            assert_eq!(next_event(&tg).0, MEStreamStarted.0 as u32);
            let t0 = Instant::now();
            stream.RequestSample(None).unwrap();
            stream.RequestSample(None).unwrap();
            assert!(
                t0.elapsed() >= Duration::from_millis(30),
                "paced to 30 a second"
            );
            for _ in 0..2 {
                let (ty, v) = next_event(&tg);
                assert_eq!(ty, MEMediaSample.0 as u32);
                let sample: IMFSample = IUnknown::try_from(&v).unwrap().cast().unwrap();
                let buf = sample.ConvertToContiguousBuffer().unwrap();
                let (mut p, mut len) = (std::ptr::null_mut(), 0u32);
                buf.Lock(&mut p, None, Some(&mut len)).unwrap();
                assert!(len as usize >= proto::NV12_SIZE);
                // the placeholder's dark corner
                assert_eq!(*p, 22);
                buf.Unlock().unwrap();
            }

            src.Stop().unwrap();
            assert_eq!(next_event(&tg).0, MEStreamStopped.0 as u32);
            assert_eq!(next_event(&sg).0, MESourceStopped.0 as u32);
            src.Shutdown().unwrap();
            assert!(src.CreatePresentationDescriptor().is_err());
            act.ShutdownObject().unwrap();
        }
    }
}
