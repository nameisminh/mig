//! The person in a camera frame, found by a small AI model: MediaPipe's selfie segmentation
//! (Apache 2.0, 462 KB, assets/models/selfie_segmentation.onnx, built into the exe), run by
//! Windows ML, which comes with Windows. For every pixel it says how sure it is that it is the
//! person: hair, hands and things held included, no guessing from the face.

use windows::AI::MachineLearning::{
    LearningModel, LearningModelBinding, LearningModelDevice, LearningModelDeviceKind, LearningModelSession, TensorFeatureDescriptor, TensorFloat,
};
use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference};
use windows::core::{HSTRING, Interface};

static MODEL: &[u8] = include_bytes!("../assets/models/selfie_segmentation.onnx");

/// The model as Windows ML takes it. The file says ONNX IR version 10 (how PyTorch 2.5 saves);
/// the onnxruntime inside Windows reads up to 9, and this small network uses nothing newer, so
/// the version field (the file's first field: bytes 08 0A) is set to 9. The file stays as published.
fn model_bytes() -> Vec<u8> {
    let mut m = MODEL.to_vec();
    if m.len() > 2 && m[0] == 0x08 && m[1] > 9 && m[1] < 0x80 {
        m[1] = 9;
    }
    m
}

/// The model, ready to run on frames.
pub struct Segmenter {
    session: LearningModelSession,
    input: HSTRING,
    output: HSTRING,
    /// the picture size it takes
    w: u32,
    h: u32,
    /// channels first (1, 3, h, w) or last (1, h, w, 3)
    nchw: bool,
}

/// A tensor's name and shape.
fn describe(d: &windows::AI::MachineLearning::ILearningModelFeatureDescriptor) -> windows::core::Result<(HSTRING, Vec<i64>)> {
    let name = d.Name()?;
    let shape = match d.cast::<TensorFeatureDescriptor>() {
        Ok(t) => {
            let s = t.Shape()?;
            (0..s.Size()?).map(|i| s.GetAt(i)).collect::<windows::core::Result<Vec<_>>>()?
        }
        Err(_) => Vec::new(),
    };
    Ok((name, shape))
}

impl Segmenter {
    pub fn new() -> windows::core::Result<Self> {
        let stream = InMemoryRandomAccessStream::new()?;
        let writer = DataWriter::CreateDataWriter(&stream)?;
        writer.WriteBytes(&model_bytes())?;
        writer.StoreAsync()?.join()?;
        writer.FlushAsync()?.join()?;
        writer.DetachStream()?;
        stream.Seek(0)?;
        let model = LearningModel::LoadFromStream(&RandomAccessStreamReference::CreateFromStream(&stream)?)?;
        let (input, ishape) = describe(&model.InputFeatures()?.GetAt(0)?)?;
        let (output, _) = describe(&model.OutputFeatures()?.GetAt(0)?)?;
        // (1, 3, h, w) or (1, h, w, 3); a free size (-1) is taken as 256
        let dim = |i: usize| ishape.get(i).copied().filter(|v| *v > 0).unwrap_or(256) as u32;
        let nchw = ishape.get(1) == Some(&3);
        let (h, w) = if nchw { (dim(2), dim(3)) } else { (dim(1), dim(2)) };
        // the graphics card when there is one that can, else the processor
        let device = LearningModelDevice::Create(LearningModelDeviceKind::DirectXHighPerformance).or_else(|_| LearningModelDevice::Create(LearningModelDeviceKind::Cpu))?;
        let session = LearningModelSession::CreateFromModelOnDevice(&model, &device)
            .or_else(|_| LearningModelSession::CreateFromModelOnDevice(&model, &LearningModelDevice::Create(LearningModelDeviceKind::Cpu)?))?;
        Ok(Segmenter { session, input, output, w, h, nchw })
    }

    /// How sure each pixel of `px` (w x h RGBA) is the person, 0..255, at the frame's size.
    pub fn person(&self, w: u32, h: u32, px: &[u8]) -> windows::core::Result<Vec<u8>> {
        let (mw, mh) = (self.w as usize, self.h as usize);
        // the frame squeezed to the model's size (each cell the average of its pixels), 0..1
        let mut data = vec![0f32; 3 * mw * mh];
        for my in 0..mh {
            let (y0, y1) = (my * h as usize / mh, ((my + 1) * h as usize / mh).max(my * h as usize / mh + 1));
            for mx in 0..mw {
                let (x0, x1) = (mx * w as usize / mw, ((mx + 1) * w as usize / mw).max(mx * w as usize / mw + 1));
                let mut acc = [0u32; 3];
                // a few samples per cell is plenty
                let (sy, sx) = (((y1 - y0) / 2).max(1), ((x1 - x0) / 2).max(1));
                let mut n = 0;
                for y in (y0..y1.min(h as usize)).step_by(sy) {
                    for x in (x0..x1.min(w as usize)).step_by(sx) {
                        let p = (y * w as usize + x) * 4;
                        acc[0] += px[p] as u32;
                        acc[1] += px[p + 1] as u32;
                        acc[2] += px[p + 2] as u32;
                        n += 1;
                    }
                }
                for c in 0..3 {
                    let v = acc[c] as f32 / (n.max(1) as f32 * 255.0);
                    let i = if self.nchw { c * mw * mh + my * mw + mx } else { (my * mw + mx) * 3 + c };
                    data[i] = v;
                }
            }
        }
        let shape: [i64; 4] = if self.nchw { [1, 3, mh as i64, mw as i64] } else { [1, mh as i64, mw as i64, 3] };
        let binding = LearningModelBinding::CreateFromSession(&self.session)?;
        binding.Bind(&self.input, &TensorFloat::CreateFromShapeArrayAndDataArray(&shape, &data)?)?;
        let result = self.session.Evaluate(&binding, &HSTRING::new())?;
        let out: TensorFloat = result.Outputs()?.Lookup(&self.output)?.cast()?;
        let shape = out.Shape()?;
        let dims: Vec<i64> = (0..shape.Size()?).map(|i| shape.GetAt(i)).collect::<windows::core::Result<_>>()?;
        let view = out.GetAsVectorView()?;
        let mut vals = vec![0f32; view.Size()? as usize];
        view.GetMany(0, &mut vals)?;
        // the mask's own size: the last two dimensions (… , h, w), or (h, w, 1) channels last
        let (oh, ow) = match dims.as_slice() {
            [.., hh, ww, 1] if *hh > 1 && *ww > 1 => (*hh as usize, *ww as usize),
            [.., hh, ww] => (*hh as usize, *ww as usize),
            _ => (mh, mw),
        };
        if vals.len() < oh * ow || oh == 0 || ow == 0 {
            return Err(windows::core::Error::from_hresult(windows::Win32::Foundation::E_UNEXPECTED));
        }
        // a score (logit) rather than a 0..1 chance: squash it
        let logits = vals.iter().any(|v| *v < -0.01 || *v > 1.01);
        // stretched back to the frame, smoothly
        let mut mask = vec![0u8; (w * h) as usize];
        for y in 0..h as usize {
            let fy = ((y as f32 + 0.5) * oh as f32 / h as f32 - 0.5).clamp(0.0, (oh - 1) as f32);
            let (y0, ty) = (fy as usize, fy.fract());
            let y1 = (y0 + 1).min(oh - 1);
            for x in 0..w as usize {
                let fx = ((x as f32 + 0.5) * ow as f32 / w as f32 - 0.5).clamp(0.0, (ow - 1) as f32);
                let (x0, tx) = (fx as usize, fx.fract());
                let x1 = (x0 + 1).min(ow - 1);
                let at = |yy: usize, xx: usize| vals[yy * ow + xx];
                let top = at(y0, x0) + (at(y0, x1) - at(y0, x0)) * tx;
                let bot = at(y1, x0) + (at(y1, x1) - at(y1, x0)) * tx;
                let mut v = top + (bot - top) * ty;
                if logits {
                    v = 1.0 / (1.0 + (-v).exp());
                }
                mask[y * w as usize + x] = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
        Ok(mask)
    }
}

#[cfg(test)]
mod tests {
    /// cargo test --release -- --ignored --nocapture segmenter_runs
    #[test]
    #[ignore]
    fn segmenter_runs() {
        use windows::core::Interface;
        let stream = windows::Storage::Streams::InMemoryRandomAccessStream::new().unwrap();
        let wr = windows::Storage::Streams::DataWriter::CreateDataWriter(&stream).unwrap();
        wr.WriteBytes(&super::model_bytes()).unwrap();
        wr.StoreAsync().unwrap().join().unwrap();
        wr.DetachStream().unwrap();
        stream.Seek(0).unwrap();
        let model = super::LearningModel::LoadFromStream(&super::RandomAccessStreamReference::CreateFromStream(&stream).unwrap()).unwrap();
        for (k, fs) in [("in", model.InputFeatures().unwrap()), ("out", model.OutputFeatures().unwrap())] {
            for i in 0..fs.Size().unwrap() {
                let d = fs.GetAt(i).unwrap();
                println!("{k}: {:?}", super::describe(&d.cast().unwrap()).unwrap());
            }
        }
        let t = std::time::Instant::now();
        let s = super::Segmenter::new().unwrap();
        println!("load: {:.0} ms ({}x{}, nchw {})", t.elapsed().as_secs_f32() * 1000.0, s.w, s.h, s.nchw);
        let (w, h) = (480u32, 360u32);
        let px: Vec<u8> = (0..w * h).flat_map(|i| [(i % 251) as u8, (i % 97) as u8, 120, 255]).collect();
        let _ = s.person(w, h, &px).unwrap();
        let t = std::time::Instant::now();
        for _ in 0..10 {
            let _ = s.person(w, h, &px).unwrap();
        }
        println!("person: {:.1} ms", t.elapsed().as_secs_f32() * 100.0);
    }
}
