// What the window shows (src/render/screen.rs): the engine's picture, and its interface over it.
//
//   dxc -T vs_6_6 -E corner -Qstrip_reflect -Fo screen_corner.dxil screen.hlsl
//   dxc -T ps_6_6 -E texel -Qstrip_reflect -Fo screen_texel.dxil screen.hlsl
//   dxc -T ps_6_6 -E scaled -Qstrip_reflect -Fo screen_scaled.dxil screen.hlsl
//   dxc -T ps_6_6 -E pane -Qstrip_reflect -Fo screen_pane.dxil screen.hlsl
//
// The interface has a size of its own, and its colours are multiplied by how much they cover. On a screen in HDR the engine makes its picture for
// that (PQ, BT.2020), but not its interface: that is brought there, its white as bright as `white` says (nits).
cbuffer C : register(b0) {
    uint under, over, what;
    float white;
    // Where in the window's buffer the picture lies: as large as this, from there on.
    float2 size, corner_at;
};
SamplerState stretch : register(s0);

static const uint COVERED = 1, UNDER_IS_PLAIN = 2, OVER_IS_PLAIN = 4;

float4 corner(uint i : SV_VertexID) : SV_Position {
    return float4(float2(i & 1, i >> 1) * 4.0 - 1.0, 0.0, 1.0);
}

float3 pq(float3 nits) {
    float3 p = pow(saturate(nits / 10000.0), 0.1593017578125);
    return pow((0.8359375 + 18.8515625 * p) / (1.0 + 18.6875 * p), 78.84375);
}

float4 brought(float4 c, float white) {
    float covers = saturate(c.a);
    float3 l = pow(saturate(c.rgb / max(covers, 1e-4)), 2.2);
    float3 wide = float3(
        dot(l, float3(0.6274039, 0.3292830, 0.0433131)),
        dot(l, float3(0.0690973, 0.9195404, 0.0113623)),
        dot(l, float3(0.0163914, 0.0880133, 0.8955953)));
    return float4(pq(wide * white) * covers, covers);
}

float4 texel(float4 at : SV_Position) : SV_Target {
    Texture2D<float4> picture = ResourceDescriptorHeap[under];
    float4 c = float4(picture.Load(int3(at.xy, 0)).rgb, 1.0);
    if (what & UNDER_IS_PLAIN)
        c = brought(c, white);
    if (what & COVERED) {
        Texture2D<float4> laid = ResourceDescriptorHeap[over];
        float4 i = laid.SampleLevel(stretch, at.xy / size, 0.0);
        if (what & OVER_IS_PLAIN)
            i = brought(i, white);
        c.rgb = c.rgb * (1.0 - i.a) + i.rgb;
    }
    return float4(c.rgb, 1.0);
}

// The same where the window's buffer has another size than the engine's picture.
//
// Smaller: each pixel is the mean of what it covers, by how much of each texel that is. (Four texels alone leave some out, and thin lines come and
// go as they move. After `area` of prior-base's crates/larp-gpu/src/planes.rs, which has it from Gimzzy's larp 3.0.0.)
float4 mean(Texture2D<float4> t, float2 at, float2 step, int2 last) {
    float2 from = at - 0.5 * step, to = at + 0.5 * step;
    int2 first = int2(floor(from)), end = min(int2(ceil(to)), first + 16);
    float4 sum = 0.0;
    float all = 0.0;
    [loop] for (int y = first.y; y < end.y; ++y) {
        float high = min(to.y, y + 1.0) - max(from.y, float(y));
        [loop] for (int x = first.x; x < end.x; ++x) {
            float covers = high * (min(to.x, x + 1.0) - max(from.x, float(x)));
            sum += covers * t.Load(int3(clamp(int2(x, y), int2(0, 0), last), 0));
            all += covers;
        }
    }
    return sum / max(all, 1e-6);
}

// Larger: a curve through the sixteen texels around it (Catmull and Rom's), no brighter and no darker than the four next to it, or edges would get
// a line beside them.
float4 parts(float f) {
    float3 p = float3(f, f * f, f * f * f);
    return float4(
        dot(p, float3(-0.5, 1.0, -0.5)),
        dot(p, float3(0.0, -2.5, 1.5)) + 1.0,
        dot(p, float3(0.5, 2.0, -1.5)),
        dot(p, float3(0.0, -0.5, 0.5)));
}

float4 curve(Texture2D<float4> t, float2 at, int2 last) {
    float2 begin = floor(at - 0.5), f = at - 0.5 - begin;
    float4 across = parts(f.x), down = parts(f.y);
    float4 sum = 0.0, least = 1e9, most = -1e9;
    [unroll] for (int y = 0; y < 4; ++y) {
        [unroll] for (int x = 0; x < 4; ++x) {
            float4 c = t.Load(int3(clamp(int2(begin) + int2(x, y) - 1, int2(0, 0), last), 0));
            sum += across[x] * down[y] * c;
            if ((x == 1 || x == 2) && (y == 1 || y == 2)) {
                least = min(least, c);
                most = max(most, c);
            }
        }
    }
    return clamp(sum, least, most);
}

// `t` as large as the picture is shown, at the pixel whose middle is `p` from where that begins.
float4 resized(Texture2D<float4> t, float2 p) {
    uint2 has;
    t.GetDimensions(has.x, has.y);
    float2 step = has / size;
    int2 last = int2(has) - 1;
    // (Each texel is a pixel: nothing is made of it.)
    if (all(has == uint2(size)))
        return t.Load(int3(p, 0));
    if (any(step > 1.0))
        return mean(t, p * step, max(step, 1.0), last);
    return curve(t, p * step, last);
}

float4 scaled(float4 at : SV_Position) : SV_Target {
    Texture2D<float4> picture = ResourceDescriptorHeap[under];
    float2 p = at.xy - corner_at;
    float4 c = float4(resized(picture, p).rgb, 1.0);
    if (what & UNDER_IS_PLAIN)
        c = brought(c, white);
    if (what & COVERED) {
        Texture2D<float4> laid = ResourceDescriptorHeap[over];
        float4 i = resized(laid, p);
        if (what & OVER_IS_PLAIN)
            i = brought(i, white);
        c.rgb = c.rgb * (1.0 - i.a) + i.rgb;
    }
    return float4(c.rgb, 1.0);
}

// A panel of ours over it, texel for texel: from where it begins on, row by row, blue in the lowest byte.
//
// This runs for pixels beside the panel as well: they are drawn four at a time, and at its edge some of the four lie outside. Nobody sees what
// comes of them, but they read too, and the card does not know how long the buffer is.
//
// Where it begins, how large it is and how bright white is stand in front of its texels, not among the root constants: with those, and NVIDIA's Reflex
// on, the menu was drawn now and then with the place and size of another panel (RTX 5080, driver 32.0.16.2147).
ByteAddressBuffer sheet : register(t0);

float4 pane(float4 at : SV_Position) : SV_Target {
    uint4 box = sheet.Load4(0);
    float nits = asfloat(sheet.Load(16));
    uint2 p = min(uint2(at.xy) - box.xy, box.zw - 1);
    uint c = sheet.Load(32 + 4 * (p.y * box.z + p.x));
    float4 t = float4(c >> 16 & 255, c >> 8 & 255, c & 255, c >> 24) / 255.0;
    return nits > 0.0 ? brought(t, nits) : t;
}
