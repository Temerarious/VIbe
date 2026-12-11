//! By hand, on the card (no title): can a texture the host writes as
//! R32_UINT be read through an R9G9B9E5_SHAREDEXP view of itself, made
//! with that format in its list of castable formats (`CreateCommittedResource3`)?
//!
//! The title packs light as R9G9B9E5 into R32_UINT textures with compute
//! shaders and samples them through R9G9B9E5 views at the same addresses
//! (`resource::alias_of`). The layer copies each such texture through a
//! buffer into a texture of the other format (`texture::alias`); in a
//! frame of 6 December 2026 those copies took 29 ms of the card's 68 ms,
//! and a direct copy from texture to texture still 18 ms. A view of the
//! written texture itself would take nothing.
//!
//! What this asks: does the runtime take R9G9B9E5 in the castable list of
//! an R32_UINT texture (and turn down a format of another width, so that a
//! yes means something), and does a pass read through such a view the
//! values another pass wrote through an R32_UINT view? The texture is made
//! in the common state and moved by legacy barriers only, in one list, as
//! the layer does (the enhanced barriers spec: the common layout "matches
//! the layout of legacy ResourceBarrier state D3D12_RESOURCE_STATE_COMMON").
//! On an RTX 3060 (driver 610.88, 6 December 2026): yes to all; R16_UINT
//! turned down with E_INVALIDARG.
//!
//! `cargo test --release -p VIbe-gpu --lib cast_probe -- --ignored --nocapture`

use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::ID3DBlob;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::{Interface, s};

/// Texels as R9G9B9E5: a mantissa of 9 bits for each of red, green and
/// blue, and an exponent of 5 bits they share.
const TEXELS: [(u32, u32, u32, u32); 4] = [(256, 511, 0, 15), (256, 384, 1, 16), (100, 200, 300, 20), (1, 0, 0, 0)];

fn packed((r, g, b, e): (u32, u32, u32, u32)) -> u32 {
    r | g << 9 | b << 18 | e << 27
}

/// What a texel reads as: each mantissa times two to the shared exponent,
/// less the bias (15) and the mantissa's bits (9).
fn decoded((r, g, b, e): (u32, u32, u32, u32)) -> [f32; 4] {
    let scale = 2f32.powi(e as i32 - 24);
    [r as f32 * scale, g as f32 * scale, b as f32 * scale, 1.0]
}

const WRITE: &str = r#"
#define RS "RootConstants(num32BitConstants = 4, b0), DescriptorTable(UAV(u0))"
cbuffer texels : register(b0) { uint4 texels; };
RWTexture2D<uint> light : register(u0);
[RootSignature(RS)]
[numthreads(4, 1, 1)]
void main(uint3 i : SV_DispatchThreadID) { light[int2(i.x, 0)] = texels[i.x]; }
"#;

const READ: &str = r#"
#define RS "DescriptorTable(SRV(t0)), UAV(u0)"
Texture2D<float4> light : register(t0);
RWByteAddressBuffer to : register(u0);
[RootSignature(RS)]
[numthreads(4, 1, 1)]
void main(uint3 i : SV_DispatchThreadID) { to.Store4(i.x * 16, asuint(light.Load(int3(i.x, 0, 0)))); }
"#;

/// A compute pipeline and its root signature, of HLSL with the root
/// signature in it.
///
/// # Safety
/// A live device.
unsafe fn pass(device: &ID3D12Device, source: &str) -> (ID3D12RootSignature, ID3D12PipelineState) {
    // SAFETY: the caller's; the source and its blob outlive the calls.
    unsafe {
        let mut code: Option<ID3DBlob> = None;
        let mut errors: Option<ID3DBlob> = None;
        let made = D3DCompile(source.as_ptr().cast(), source.len(), s!("probe"), None, None, s!("main"), s!("cs_5_1"), 0, 0, &mut code, Some(&mut errors));
        if made.is_err() {
            let e = errors.expect("compile errors");
            let text = std::slice::from_raw_parts(e.GetBufferPointer().cast::<u8>(), e.GetBufferSize());
            panic!("the pass does not compile: {}", String::from_utf8_lossy(text));
        }
        let code = code.expect("the pass");
        let bytes = std::slice::from_raw_parts(code.GetBufferPointer().cast::<u8>(), code.GetBufferSize());
        let root: ID3D12RootSignature = device.CreateRootSignature(0, bytes).expect("a root signature");
        let pso = device
            .CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&root),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: bytes.as_ptr().cast(), BytecodeLength: bytes.len() },
                ..Default::default()
            })
            .expect("a pipeline");
        (root, pso)
    }
}

/// A 4x1 R32_UINT texture shaders may write, with `castable` in its list
/// of castable formats; the runtime's answer.
///
/// # Safety
/// A live device.
unsafe fn texture(device: &ID3D12Device10, castable: DXGI_FORMAT) -> windows::core::Result<ID3D12Resource> {
    let desc = D3D12_RESOURCE_DESC1 {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: 4,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: DXGI_FORMAT_R32_UINT,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: the caller's; the description and list outlive the call.
    unsafe {
        device.CreateCommittedResource3(
            &D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
            D3D12_HEAP_FLAG_NONE,
            &desc,
            D3D12_BARRIER_LAYOUT_COMMON,
            None,
            None,
            Some(&[castable]),
            &mut made,
        )?;
    }
    Ok(made.expect("a texture"))
}

#[test]
#[ignore = "wants the card"]
fn r32_uint_read_as_r9g9b9e5() {
    // SAFETY: plain object creation and use on one thread; every list is
    // waited for before what it used is read or released.
    unsafe {
        let factory: IDXGIFactory6 = CreateDXGIFactory1().expect("a factory");
        let adapter: IDXGIAdapter3 = factory.EnumAdapterByGpuPreference(0, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE).expect("the card");
        let mut device: Option<ID3D12Device> = None;
        D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_12_0, &mut device).expect("a device");
        let device = device.expect("a device");
        let mut o3 = D3D12_FEATURE_DATA_D3D12_OPTIONS3::default();
        let _ = device.CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS3, (&raw mut o3).cast(), size_of_val(&o3) as u32);
        let mut o12 = D3D12_FEATURE_DATA_D3D12_OPTIONS12::default();
        let _ = device.CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS12, (&raw mut o12).cast(), size_of_val(&o12) as u32);
        let desc = adapter.GetDesc1().expect("the card's description");
        let name = String::from_utf16_lossy(&desc.Description).trim_end_matches('\0').to_owned();
        println!(
            "{name}: casting fully typed formats {}, relaxed format casting {}, enhanced barriers {}",
            o3.CastingFullyTypedFormatSupported.as_bool(),
            o12.RelaxedFormatCastingSupported.as_bool(),
            o12.EnhancedBarriersSupported.as_bool()
        );
        let ten: ID3D12Device10 = device.cast().expect("ID3D12Device10 (castable formats)");
        // A format of another width: a runtime that checks the list turns it down.
        let narrow = texture(&ten, DXGI_FORMAT_R16_UINT);
        println!("R16_UINT in the castable list of an R32_UINT texture: {:?}", narrow.as_ref().map(|_| "taken").map_err(|e| e.code()));
        let light = match texture(&ten, DXGI_FORMAT_R9G9B9E5_SHAREDEXP) {
            Ok(t) => t,
            Err(e) => panic!("R9G9B9E5_SHAREDEXP in the castable list of an R32_UINT texture is turned down: {e}"),
        };
        println!("R9G9B9E5_SHAREDEXP in the castable list of an R32_UINT texture: taken");

        let queue: ID3D12CommandQueue =
            device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() }).expect("a queue");
        let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).expect("an allocator");
        let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None).expect("a list");
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).expect("a fence");
        let mut waited = 0u64;
        let mut run = |list: &ID3D12GraphicsCommandList| {
            list.Close().expect("the list closes");
            queue.ExecuteCommandLists(&[Some(list.cast().expect("a list"))]);
            waited += 1;
            queue.Signal(&fence, waited).expect("a signal");
            fence.SetEventOnCompletion(waited, windows::Win32::Foundation::HANDLE::default()).expect("the card ran the list");
        };
        let heap: ID3D12DescriptorHeap = device
            .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                NumDescriptors: 2,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                NodeMask: 0,
            })
            .expect("a view heap");
        let step = u64::from(device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV));
        let (cpu, gpu) = (heap.GetCPUDescriptorHandleForHeapStart(), heap.GetGPUDescriptorHandleForHeapStart());
        let second_cpu = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: cpu.ptr + step as usize };
        let second_gpu = D3D12_GPU_DESCRIPTOR_HANDLE { ptr: gpu.ptr + step };
        device.CreateUnorderedAccessView(
            &light,
            None,
            Some(&D3D12_UNORDERED_ACCESS_VIEW_DESC {
                Format: DXGI_FORMAT_R32_UINT,
                ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
                ..Default::default()
            }),
            cpu,
        );
        device.CreateShaderResourceView(
            &light,
            Some(&D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: DXGI_FORMAT_R9G9B9E5_SHAREDEXP,
                ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
            }),
            second_cpu,
        );
        let out_desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: 256,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        };
        let buffer = |kind, flags, state| {
            let mut made: Option<ID3D12Resource> = None;
            device
                .CreateCommittedResource(
                    &D3D12_HEAP_PROPERTIES { Type: kind, ..Default::default() },
                    D3D12_HEAP_FLAG_NONE,
                    &D3D12_RESOURCE_DESC { Flags: flags, ..out_desc },
                    state,
                    None,
                    &mut made,
                )
                .expect("a buffer");
            made.expect("a buffer")
        };
        let out = buffer(D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COMMON);
        let back = buffer(D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_COPY_DEST);
        let (write_root, write) = pass(&device, WRITE);
        let (read_root, read) = pass(&device, READ);
        // As the layer uses it (`crate::resource::light_in_place`): made in
        // the common state, moved by the host's (legacy) barriers only, in
        // one list. Twice: written, read, written other texels, read again.
        let rounds = [TEXELS, [TEXELS[3], TEXELS[2], TEXELS[1], TEXELS[0]]];
        let moved = |before: D3D12_RESOURCE_STATES, after: D3D12_RESOURCE_STATES| D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                    pResource: std::mem::transmute_copy(&light),
                    Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                    StateBefore: before,
                    StateAfter: after,
                }),
            },
        };
        list.SetDescriptorHeaps(&[Some(heap.clone())]);
        let mut state = D3D12_RESOURCE_STATE_COMMON;
        for (round, texels) in rounds.iter().enumerate() {
            let texels = texels.map(packed);
            // The title's way: a pass writes the texels through the R32_UINT view.
            list.ResourceBarrier(&[moved(state, D3D12_RESOURCE_STATE_UNORDERED_ACCESS)]);
            list.SetComputeRootSignature(&write_root);
            list.SetPipelineState(&write);
            list.SetComputeRoot32BitConstants(0, 4, texels.as_ptr().cast(), 0);
            list.SetComputeRootDescriptorTable(1, gpu);
            list.Dispatch(1, 1, 1);
            // Another reads them through the R9G9B9E5 view of the same texture.
            list.ResourceBarrier(&[moved(D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE)]);
            state = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
            list.SetComputeRootSignature(&read_root);
            list.SetPipelineState(&read);
            list.SetComputeRootDescriptorTable(0, second_gpu);
            list.SetComputeRootUnorderedAccessView(1, out.GetGPUVirtualAddress() + 64 * round as u64);
            list.Dispatch(1, 1, 1);
        }
        list.ResourceBarrier(&[moved(state, D3D12_RESOURCE_STATE_COMMON)]);
        run(&list);
        allocator.Reset().expect("the allocator resets");
        list.Reset(&allocator, None).expect("the list resets");
        list.CopyBufferRegion(&back, 0, &out, 0, 128);
        run(&list);
        let mut seen = std::ptr::null_mut();
        back.Map(0, None, Some(&mut seen)).expect("the read-back buffer maps");
        let got = std::slice::from_raw_parts(seen.cast::<[f32; 4]>(), 8).to_vec();
        device.GetDeviceRemovedReason().expect("the device stands");
        let mut wrong = 0;
        for (texel, got) in rounds.iter().flatten().zip(&got) {
            let want = decoded(*texel);
            let same = want == *got;
            wrong += usize::from(!same);
            println!("  {:#010x}: read {got:?}, R9G9B9E5 says {want:?}{}", packed(*texel), if same { "" } else { "  <- not the same" });
        }
        assert_eq!(wrong, 0, "texels written as R32_UINT did not read as their R9G9B9E5 values");
    }
}
