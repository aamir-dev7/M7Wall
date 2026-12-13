cbuffer M7Uniforms : register(b0) {
    float4 viewport;
    float4 tint;
    float4 audio;
    float4 geometry;
    float4 mouse;
};

float hash21(float2 p) {
    return frac(sin(dot(p, float2(127.1, 311.7))) * 43758.5453);
}

float noise(float2 p) {
    float2 i = floor(p);
    float2 f = frac(p);
    f = f * f * (3.0 - 2.0 * f);
    return lerp(lerp(hash21(i), hash21(i + float2(1, 0)), f.x),
                lerp(hash21(i + float2(0, 1)), hash21(i + 1.0), f.x), f.y);
}

float4 fs_main(float2 uv : TEXCOORD0) : SV_Target {
    float2 aspectUv = uv * float2(viewport.w, 1.0);
    float2 delta = (uv - mouse.xy) * float2(viewport.w, 1.0);
    float distanceToMouse = length(delta);
    float inside = mouse.w;
    float hand = exp(-distanceToMouse * 7.0) * inside;
    float click = mouse.z * inside;

    float flow = hand * sin(distanceToMouse * 35.0 - viewport.z * 2.2) * 0.012;
    float2 warped = uv + normalize(delta + 0.0001) * flow;
    float paperGrain = noise(warped * viewport.xy * 0.18) * 0.045;
    paperGrain += (hash21(floor(warped * viewport.xy)) - 0.5) * 0.025;
    float3 paper = float3(0.91, 0.87, 0.78) + paperGrain;

    float2 plumeUv = warped - float2(0.49, 0.53);
    plumeUv *= float2(viewport.w, 1.0);
    float bend = sin(plumeUv.y * 8.0 + viewport.z * 0.16) * 0.025;
    float plume = exp(-abs(plumeUv.x - bend) * 10.0)
                * exp(-abs(plumeUv.y) * 2.8);
    float bloom = exp(-dot(plumeUv * float2(0.72, 1.25), plumeUv * float2(0.72, 1.25)) * 15.0);
    float inkMask = saturate(plume * 0.62 + bloom * 0.78);
    inkMask *= 0.84 + 0.16 * noise(warped * 37.0 + viewport.z * 0.08);

    float pulse = abs(distanceToMouse - (0.04 + fmod(viewport.z * 0.24, 0.13)));
    inkMask = saturate(inkMask + hand * 0.30);
    float3 ink = lerp(float3(0.20, 0.31, 0.35), float3(0.48, 0.29, 0.23),
                      smoothstep(0.18, 0.72, noise(warped * 11.0)));
    float3 color = lerp(paper, ink, inkMask);
    color = lerp(color, float3(0.68, 0.40, 0.29),
                 (1.0 - smoothstep(0.002, 0.013, pulse)) * click * 0.65);
    color *= tint.rgb;
    return float4(color, 1.0);
}
