use super::super::generate::Copies;
use super::super::testgpu::{Gpu, committed};
use super::*;

const SAID: Said = Said {
    render: [128, 64],
    vectors_size: [128, 64],
    vectors_scale: [1.0; 2],
    jitter: [0.0; 2],
    reset: false,
    planes: [900.0, 0.2],
    fov: 1.0,
    inverted: true,
    vectors_jittered: false,
};

#[test]
fn six_passes_do_the_work_of_the_sixteen() {
    let all: Vec<_> = turns(false).collect();
    assert_eq!((all.len(), &all[..3], all[15]), (16, &[(CLEAR, 0), (KEYS, 0), (SCATTER, 0)][..], (RESOLVE, 0)));
    assert_eq!(all[3..9], [0, 1, 2, 3, 4, 5].map(|l| (DOWN, l)));
    assert_eq!(all[9..15], [5, 4, 3, 2, 1, 0].map(|l| (UP, l)));
    let few: Vec<_> = turns(true).collect();
    assert_eq!(few, [(CLEAR, 0), (KEYS, 0), (SCATTER, 0), (DOWN3, 0), (DOWN3, 3), (RESOLVE_FILL, 0)]);
    // A thread of the pass for three levels writes the 4x4, 2x2 and 1 cells over its place: together all that the others write.
    for size in [[1120, 624], [1083, 601], [1, 1], [65, 9]] {
        for (pass, l) in turns(true).filter(|&(pass, _)| pass == DOWN3) {
            let over = threads(pass, l, size, [0; 2]);
            for step in 1..=DOWN_STEP {
                let cells = level(size, l + step);
                assert_eq!(cells, threads(DOWN, l + step - 1, size, [0; 2]));
                assert_eq!(cells.map(|n| ((n - 1) >> (DOWN_STEP - step)) + 1), over, "{size:?}, level {}", l + step);
            }
        }
    }
}

#[test]
fn what_the_program_is_told_lies_where_it_reads() {
    use std::mem::offset_of;
    assert_eq!([offset_of!(Constants, t), offset_of!(Constants, planes), offset_of!(Constants, tail)], [40, 52, 60]);
    // (Two numbers together never lie across the end of four.)
    assert_eq!([offset_of!(Constants, jitter), offset_of!(Constants, jitter_a), offset_of!(Constants, white)], [64, 72, 80]);
}

#[test]
fn numbers_of_a_frame_that_say_nothing_are_not_taken() {
    let with = |jitter, vectors_size| super::jitter(&Said { jitter, vectors_size, ..SAID });
    assert_eq!(with([0.25, -0.4], SAID.render), [0.25, -0.4]);
    assert_eq!([with([0.25, -0.4], [256, 128]), with([f32::NAN, 0.0], SAID.render), with([3.0, 0.0], SAID.render)], [[0.0; 2]; 3]);
    assert_eq!(super::scale(&Said { vectors_scale: [0.0, -2.0], ..SAID }), [1.0, -2.0]);
    assert_eq!(of_marks(marks(&Said { vectors_size: [3440, 1440], ..SAID })), [3440, 1440]);
    assert_eq!((rules(""), rules("nogap, mvflip,nofringe,what")), (0, 8 | 256 | 0x8000_0000));
}

/// What a scene shows at a place: no two places a few pixels apart are alike.
fn scene(x: f32, y: f32) -> [f32; 3] {
    let turn = std::f32::consts::TAU;
    [128.0 + 100.0 * (turn * x / 40.0).sin(), 128.0 + 100.0 * (turn * x / 40.0).cos(), 128.0 + 80.0 * (turn * y / 32.0).sin()]
}

/// The scene moved to the right by so much.
fn moved(size: [u32; 2], by: f32) -> Vec<u32> {
    let texel = |x: u32, y: u32| scene(x as f32 + 0.5 - by, y as f32 + 0.5).iter().enumerate().fold(0xff00_0000, |t, (i, c)| t | (c.round() as u32) << (8 * i));
    (0..size[1]).flat_map(|y| (0..size[0]).map(move |x| texel(x, y))).collect()
}

fn fill(gpu: &Gpu, texture: &ID3D12Resource, format: DXGI_FORMAT, size: [u32; 2], all: &[u32]) {
    let bytes: Vec<u8> = all.iter().flat_map(|v| v.to_le_bytes()).collect();
    let buffer = committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, bytes.len() as u64, D3D12_RESOURCE_FLAG_NONE);
    gpu.write_buffer(&buffer, 0, &bytes);
    // SAFETY: an open list; a texture that is there, at home before and behind it.
    gpu.run(|list| unsafe {
        generate::turn(list, &[texture], Lie::Home, Lie::CopiedInto);
        Gpu::records_rows(list, texture, &buffer, format, size, size[0] * 4, true);
        generate::turn(list, &[texture], Lie::CopiedInto, Lie::Home);
    });
}

fn words(gpu: &Gpu, texture: &ID3D12Resource, format: DXGI_FORMAT, size: [u32; 2]) -> Vec<u32> {
    let bytes = u64::from(size[0] * size[1] * 4);
    let buffer = committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, bytes, D3D12_RESOURCE_FLAG_NONE);
    gpu.copy_rows(texture, &buffer, format, size, size[0] * 4, false);
    gpu.read_buffer(&buffer, 0, bytes).chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
}

/// By how much the worst texel is off, away from the edges.
fn off(size: [u32; 2], is: &[u32], want: &[u32]) -> u32 {
    let inner = |i: usize| (24..size[0] - 24).contains(&(i as u32 % size[0])) && (8..size[1] - 8).contains(&(i as u32 / size[0]));
    let apart = |a: u32, b: u32| (0..3).map(|c| (a >> (8 * c) & 255).abs_diff(b >> (8 * c) & 255)).max().unwrap_or(0);
    is.iter().zip(want).enumerate().filter(|&(i, _)| inner(i)).map(|(_, (&a, &b))| apart(a, b)).max().unwrap_or(0)
}

/// A scene that goes eight pixels to the right in a frame: the pictures between show it on its way, in either form and with 16 passes or 6, for movements
/// of the drawn size and of the output's, and as for a queue of its own. With nothing before it a frame is shown as it is.
#[test]
fn pictures_between_two_show_the_scene_on_its_way() {
    let Some(gpu) = Gpu::get() else { return };
    const SIZE: [u32; 2] = [256, 128];
    const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;
    const MOVES_AS: DXGI_FORMAT = DXGI_FORMAT_R16G16_FLOAT;
    let texture = |size, format, flags| generate::texture(&gpu.device, &generate::plain(size, format, flags)).unwrap();
    let depth = texture(SAID.render, DXGI_FORMAT_R32_FLOAT, D3D12_RESOURCE_FLAG_NONE);
    fill(&gpu, &depth, DXGI_FORMAT_R32_FLOAT, SAID.render, &[0.1f32.to_bits(); 128 * 64]);
    let pictures = [0.0, 8.0].map(|by| {
        let t = texture(SIZE, FORMAT, D3D12_RESOURCE_FLAG_NONE);
        fill(&gpu, &t, FORMAT, SIZE, &moved(SIZE, by));
        t
    });
    // From this frame back to the one before: 4 of the drawn pixels, or 8 of the output's (as halves).
    for (vectors_size, back, apart) in [(SAID.render, 0xC400u32, false), (SIZE, 0xC800, false), (SAID.render, 0xC400, true)] {
        let vectors = texture(vectors_size, MOVES_AS, D3D12_RESOURCE_FLAG_NONE);
        fill(&gpu, &vectors, MOVES_AS, vectors_size, &vec![back; (vectors_size[0] * vectors_size[1]) as usize]);
        let said = Said { vectors_size, ..SAID };
        let inputs = Inputs { copies: Arc::new(Copies::for_tests(depth.clone(), vectors)), said, view: None, consumed: Default::default() };
        for (fine, fewer) in [(false, false), (false, true), (true, false), (true, true)] {
            let programs = Arc::new(Programs::new(&gpu.device, fine, fewer).unwrap());
            let of = For { size: SIZE, format: FORMAT, render: said.render };
            for each in [1u32, 3] {
                let into: Vec<_> = (0..each).map(|_| texture(SIZE, FORMAT, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)).collect();
                let context = Context::with(programs.clone(), of, marks(&said), apart).unwrap();
                let record = |picture: &ID3D12Resource, reset| {
                    // SAFETY: a list that has run before anything goes.
                    gpu.run(|list| unsafe { context.record(list, &Work { picture, into: &into, inputs: &inputs, reset }) }.unwrap());
                };
                let what = format!("movements {vectors_size:?}, apart {apart}, fine {fine}, fewer {fewer}, {each} to a frame");
                // Nothing before it, and nobody said so.
                record(&pictures[1], false);
                into.iter().for_each(|t| assert_eq!(off(SIZE, &words(&gpu, t, FORMAT, SIZE), &moved(SIZE, 8.0)), 0, "{what}"));
                // One that begins anew is only kept.
                record(&pictures[0], true);
                into.iter().for_each(|t| assert_eq!(off(SIZE, &words(&gpu, t, FORMAT, SIZE), &moved(SIZE, 8.0)), 0, "{what}"));
                record(&pictures[1], false);
                for (k, t) in into.iter().enumerate() {
                    let by = 8.0 * (k + 1) as f32 / (each + 1) as f32;
                    let worst = off(SIZE, &words(&gpu, t, FORMAT, SIZE), &moved(SIZE, by));
                    assert!(worst <= 3, "{what}: picture {k} is off by {worst}");
                }
            }
        }
    }
    let said = gpu.complaints();
    assert!(said.is_empty(), "{}", said.join(" | "));
}

/// More lists than there are tables, one after the other: each has its own.
#[test]
fn many_frames_go_round_in_the_tables() {
    let Some(gpu) = Gpu::get() else { return };
    let of = For { size: SAID.render, format: DXGI_FORMAT_R10G10B10A2_UNORM, render: SAID.render };
    let texture = |format, flags| generate::texture(&gpu.device, &generate::plain(SAID.render, format, flags)).unwrap();
    let copies = Copies::for_tests(texture(DXGI_FORMAT_R32_FLOAT, D3D12_RESOURCE_FLAG_NONE), texture(DXGI_FORMAT_R16G16_FLOAT, D3D12_RESOURCE_FLAG_NONE));
    let inputs = Inputs { copies: Arc::new(copies), said: SAID, view: None, consumed: Default::default() };
    let picture = texture(of.format, D3D12_RESOURCE_FLAG_NONE);
    let into: Vec<_> = (0..MOST).map(|_| texture(of.format, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)).collect();
    let context = Context::new(&gpu.device, of, marks(&SAID)).unwrap();
    for _ in 0..2 * RUNS {
        // SAFETY: a list that has run before anything goes.
        gpu.run(|list| unsafe { context.record(list, &Work { picture: &picture, into: &into, inputs: &inputs, reset: false }) }.unwrap());
    }
    // Inputs of another size are not for it.
    let other = Inputs { said: Said { vectors_size: [64, 64], ..SAID }, ..inputs };
    // SAFETY: as above; nothing is recorded.
    gpu.run(|list| assert!(unsafe { context.record(list, &Work { picture: &picture, into: &into, inputs: &other, reset: false }) }.is_err()));
    assert!(ready(&gpu.device));
    let said = gpu.complaints();
    assert!(said.is_empty(), "{}", said.join(" | "));
}
