cbuffer M7Uniforms : register(b0) {
    float4 viewport;
    float4 tint;
    float4 audio;
    float4 geometry;
    float4 mouse;
};

float roundedBox(float2 p, float2 size, float radius) {
    float2 q = abs(p) - size + radius;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
}

float hash21(float2 p) {
    return frac(sin(dot(p, float2(127.1, 311.7))) * 43758.5453);
}

float4 fs_main(float2 uv : TEXCOORD0) : SV_Target {
    float aspect = viewport.w;
    float2 p = uv;
    float2 mouseDelta = (p - mouse.xy) * float2(aspect, 1.0);
    float influence = exp(-dot(mouseDelta, mouseDelta) * 22.0) * mouse.w;
    p += normalize(mouseDelta + 0.0001) * influence * 0.018;

    float2 paperUv = p * float2(5.0, 3.7);
    float2 cell = floor(paperUv);
    float2 q = frac(paperUv) - 0.5;
    float kind = fmod(cell.x + cell.y * 2.0, 4.0);
    float3 paper = float3(0.91, 0.86, 0.76);
    float3 ink = lerp(float3(0.28, 0.43, 0.39), float3(0.70, 0.38, 0.32), hash21(cell));

    float d = 1.0;
    if (kind < 1.0) {
        float leaf = roundedBox(q - float2(0.0, 0.04), float2(0.12, 0.22), 0.11);
        float vein = abs(q.x + q.y * 0.38) - 0.009;
        d = min(leaf, max(-leaf, vein));
        d = min(d, abs(q.x) - 0.008);
        d = min(d, abs(q.y + 0.04) - 0.15);
    } else if (kind < 2.0) {
        float2 sun = q - float2(-0.03, 0.02);
        float rays = abs(frac(atan2(sun.y, sun.x) * 1.91) - 0.5);
        d = min(length(sun) - 0.105, max(length(sun) - 0.15, rays - 0.07));
    } else if (kind < 3.0) {
        float2 cat = q - float2(0.0, 0.025);
        float face = length(cat * float2(1.0, 0.9)) - 0.13;
        float ears = min(length(cat - float2(-0.09, -0.105)) - 0.062,
                         length(cat - float2(0.09, -0.105)) - 0.062);
        float eyes = min(length(cat - float2(-0.045, 0.02)) - 0.012,
                         length(cat - float2(0.045, 0.02)) - 0.012);
        d = min(max(face, -ears), eyes);
    } else {
        d = length(q) - 0.085;
        for (int i = 0; i < 5; i++) {
            float a = 6.28318 * i / 5.0;
            float2 petal = q - float2(cos(a), sin(a)) * 0.105;
            d = min(d, length(petal) - 0.058);
        }
    }

    float edge = max(fwidth(d), 0.0015);
    float stamp = 1.0 - smoothstep(-edge, edge, d);
    float grain = (hash21(floor(p * viewport.xy * 0.45)) - 0.5) * 0.035;
    float3 color = paper + grain;
    color = lerp(color, ink, stamp * 0.84);

    float click = mouse.z * mouse.w;
    float ring = abs(length(mouseDelta) - (0.08 + fmod(viewport.z * 0.28, 0.11)));
    color = lerp(color, float3(0.77, 0.48, 0.31), (1.0 - smoothstep(0.002, 0.012, ring)) * click * 0.55);
    color *= tint.rgb;
    return float4(color, 1.0);
}
