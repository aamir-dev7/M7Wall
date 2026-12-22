// M7Wallpaper interactive HLSL shader: ronin_storm.hlsl
// Blood Moon Rainy Rooftop — 360-degree Stickman Samurai Arena.
// Move the mouse fast and tap rapidly to unleash faster katana dash-slashes,
// wider crescent energy arcs, hitstop multi-kills, sparks, and shockwaves.
// Contract: M7Uniforms (b0) + M7Arena (b1), fs_main entry (ps_5_0 FXC & ps_6_0 DXC SPIR-V).

cbuffer M7Uniforms : register(b0) {
    float4 viewport; // xy = pixels, z = seconds, w = aspect
    float4 tint;
    float4 audio;    // normalized bass / low-mid / high-mid / overall
    float4 geometry; // canvas scale for Fill/Fit/Stretch
    float4 mouse;    // xy = pointer uv, z = left button, w = pointer here
};

cbuffer M7Arena : register(b1) {
    float4 hero;           // xy = arena pos, z = facing angle, w = dash pose (0..1)
    float4 hero_anim;      // x = swing phase, y = blade angle, z = frenzy (0..1), w = impact flash
    float4 camera;         // xy = shake offset, z = shockwave (0..1), w = lightning flash (0..1)
    float4 stats;          // x = kills, y = combo, z = cps energy, w = mouse speed
    float4 cursor_state;   // xy = cursor arena pos, z = tap impulse, w = aim angle
    float4 enemies[16];    // xy = pos, z = kind (0=dead,1=runner,2=brute,3=dying), w = phase/death_t
    float4 enemy_meta[16]; // xy = dir/slice, z = scale, w = flash/telegraph
    float4 slashes[8];     // xy = origin, z = angle, w = age (0..1; >=1 inactive)
    float4 slash_meta[8];  // x = half span, y = radius, z = intensity, w = style (0/1/2)
    float4 sparks[12];     // xy = origin, z = angle, w = age (0..1; >=1 inactive)
};

struct Varyings {
    float4 position : SV_Position;
    float2 uv : TEXCOORD0;
};

static const float PI = 3.14159265;
static const float TAU = 6.28318530;
static const float HORIZON_Y = 0.21;

float hash21(float2 p) {
    float3 p3 = frac(float3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return frac((p3.x + p3.y) * p3.z);
}

float hash11(float p) {
    p = frac(p * 0.1031);
    p *= p + 33.33;
    p *= p + p;
    return frac(p);
}

float noise(float2 p) {
    float2 i = floor(p);
    float2 f = frac(p);
    float2 u = f * f * (3.0 - 2.0 * f);
    float a = hash21(i);
    float b = hash21(i + float2(1.0, 0.0));
    float c = hash21(i + float2(0.0, 1.0));
    float d = hash21(i + float2(1.0, 1.0));
    return lerp(lerp(a, b, u.x), lerp(c, d, u.x), u.y);
}

float fbm(float2 p) {
    float v = 0.0;
    float a = 0.52;
    float2x2 rot = float2x2(0.80, -0.60, 0.60, 0.80);
    [unroll]
    for (int i = 0; i < 4; ++i) {
        v += a * noise(p);
        p = mul(rot, p) * 2.04 + float2(1.7, 9.2);
        a *= 0.5;
    }
    return v;
}

float wrapAngle(float a) {
    return atan2(sin(a), cos(a));
}

float sdSegment(float2 p, float2 a, float2 b) {
    float2 pa = p - a;
    float2 ba = b - a;
    float denom = max(dot(ba, ba), 1e-6);
    float h = saturate(dot(pa, ba) / denom);
    return length(pa - ba * h);
}

float sdBox(float2 p, float2 b) {
    float2 d = abs(p) - b;
    return length(max(d, 0.0)) + min(max(d.x, d.y), 0.0);
}

float sdTaperedSeg(float2 p, float2 a, float2 b, float ra, float rb) {
    float2 pa = p - a;
    float2 ba = b - a;
    float h = saturate(dot(pa, ba) / max(dot(ba, ba), 1e-6));
    return length(pa - ba * h) - lerp(ra, rb, h);
}

// 7-segment SDF digit for minimal crisp diegetic kill/combo HUD.
float sdDigit(float2 p, int digit) {
    float2 s = float2(0.42, 0.72);
    float t = 0.11;
    // Bitmask order: a(top), b(tr), c(br), d(bot), e(bl), f(tl), g(mid)
    int mask = 0;
    if (digit == 0) mask = 0x3F;
    else if (digit == 1) mask = 0x06;
    else if (digit == 2) mask = 0x5B;
    else if (digit == 3) mask = 0x4F;
    else if (digit == 4) mask = 0x66;
    else if (digit == 5) mask = 0x6D;
    else if (digit == 6) mask = 0x7D;
    else if (digit == 7) mask = 0x07;
    else if (digit == 8) mask = 0x7F;
    else if (digit == 9) mask = 0x6F;

    float d = 1e4;
    if ((mask & 1) != 0) d = min(d, sdSegment(p, float2(-s.x, s.y), float2(s.x, s.y)));
    if ((mask & 2) != 0) d = min(d, sdSegment(p, float2(s.x, s.y), float2(s.x, 0.0)));
    if ((mask & 4) != 0) d = min(d, sdSegment(p, float2(s.x, 0.0), float2(s.x, -s.y)));
    if ((mask & 8) != 0) d = min(d, sdSegment(p, float2(-s.x, -s.y), float2(s.x, -s.y)));
    if ((mask & 16) != 0) d = min(d, sdSegment(p, float2(-s.x, 0.0), float2(-s.x, -s.y)));
    if ((mask & 32) != 0) d = min(d, sdSegment(p, float2(-s.x, s.y), float2(-s.x, 0.0)));
    if ((mask & 64) != 0) d = min(d, sdSegment(p, float2(-s.x, 0.0), float2(s.x, 0.0)));
    return d - t;
}

float renderNumber(float2 p, float2 anchor, float scale, int value, float aa) {
    float2 q = (p - anchor) / max(scale, 1e-4);
    int v = clamp(value, 0, 9999);
    int count = (v >= 1000) ? 4 : (v >= 100) ? 3 : (v >= 10) ? 2 : 1;
    if (q.y < -1.1 || q.y > 1.1 || q.x > 0.7 || q.x < -(float(count) * 1.45 + 0.3)) {
        return 0.0;
    }
    float cov = 0.0;
    uint temp = uint(v);
    [unroll]
    for (int i = 0; i < 4; ++i) {
        if (i >= count) break;
        int digit = int(temp % 10u);
        temp /= 10u;
        float2 dp = q - float2(-float(i) * 1.42, 0.0);
        float d = sdDigit(dp, digit);
        cov = max(cov, smoothstep(aa / scale + 0.03, -0.02, d));
    }
    return cov;
}

// Traditional Torii gate silhouette on the distant ridge.
float toriiMask(float2 p, float2 base, float s) {
    float2 q = (p - base) / s;
    if (abs(q.x) > 1.6 || q.y < 0.0 || q.y > 1.35) return 0.0;
    float d = 1e4;
    // Two vertical pillars
    d = min(d, sdBox(q - float2(-0.62, 0.48), float2(0.065, 0.50)));
    d = min(d, sdBox(q - float2(0.62, 0.48), float2(0.065, 0.50)));
    // Lower crossbeam (nuki)
    d = min(d, sdBox(q - float2(0.0, 0.78), float2(0.95, 0.048)));
    // Upper curved lintel (kasagi)
    float curve = 0.14 * q.x * q.x;
    d = min(d, sdBox(q - float2(0.0, 1.00 + curve * 0.65), float2(1.18, 0.062)));
    d = min(d, sdBox(q - float2(0.0, 1.07 + curve * 0.85), float2(1.30, 0.038)));
    // Center tablet
    d = min(d, sdBox(q - float2(0.0, 0.90), float2(0.09, 0.11)));
    return smoothstep(0.02, -0.015, d);
}

// Rain streaks (slanted crisp streaks).
float rainLayer(float2 p, float t, float scale, float speed, float density) {
    float2 q = float2(p.x + p.y * 0.24, p.y) * scale;
    q.y += t * speed;
    float2 cell = floor(q);
    float2 f = frac(q);
    float rnd = hash21(cell);
    float x = lerp(0.18, 0.82, frac(rnd * 17.3));
    float width = 0.024 + 0.018 * hash11(rnd * 31.7);
    float streakX = exp(-pow(abs(f.x - x) / width, 2.0));
    float streakY = smoothstep(0.08, 0.55, f.y) * smoothstep(0.98, 0.75, f.y);
    return step(1.0 - density, rnd) * streakX * streakY;
}

// Slashed lightning bolt crackling behind clouds.
float lightningBolt(float2 p, float t, float flash) {
    if (flash <= 0.05) return 0.0;
    float seed = floor(t * 0.25);
    float bx = (hash11(seed * 13.7) - 0.5) * 1.1;
    if (p.y < HORIZON_Y - 0.02 || abs(p.x - bx) > 0.35) return 0.0;
    float yNorm = saturate((0.55 - p.y) / 0.36);
    float jag = (noise(float2(p.y * 18.0, seed * 7.1)) - 0.5) * 0.14 * yNorm;
    jag += (noise(float2(p.y * 46.0, seed * 19.3)) - 0.5) * 0.04;
    float d = abs(p.x - (bx + jag));
    float core = exp(-d * 180.0);
    float glow = exp(-d * 24.0) * 0.42;
    return (core + glow) * flash;
}

// Background sky, Blood Moon, clouds, mountains, and torii silhouette.
float3 renderSky(float2 p, float t, float lightning, float frenzy, float bass) {
    float skyH = saturate((p.y - HORIZON_Y) / (0.5 - HORIZON_Y));
    float3 topCol = float3(0.020, 0.018, 0.042);
    float3 midCol = float3(0.095, 0.020, 0.036);
    float3 lowCol = lerp(float3(0.24, 0.030, 0.045), float3(0.40, 0.048, 0.050), frenzy * 0.55);
    float3 col = lerp(lowCol, midCol, smoothstep(0.0, 0.48, skyH));
    col = lerp(col, topCol, smoothstep(0.35, 1.0, skyH));

    // Massive Blood Moon
    float2 moonPos = float2(0.0, 0.325);
    float moonR = 0.175 + bass * 0.008;
    float2 mp = p - moonPos;
    float md = length(mp);
    float moonGlow = exp(-md * 3.4) * (0.65 + frenzy * 0.30);
    float moonWide = exp(-md * 1.45) * 0.28;
    col += float3(0.95, 0.13, 0.15) * (moonGlow + moonWide);

    if (md < moonR + 0.02) {
        float moonMask = smoothstep(moonR + 0.004, moonR - 0.003, md);
        float2 muv = mp / moonR;
        float crater = fbm(muv * 3.4 + float2(2.1, -1.3));
        float fine = noise(muv * 11.0 + float2(5.4, 3.2));
        float shade = saturate(0.55 + 0.45 * (crater * 0.72 + fine * 0.28));
        float rim = smoothstep(0.72, 1.0, md / moonR);
        float3 moonBody = lerp(float3(0.62, 0.05, 0.06), float3(1.18, 0.32, 0.22), shade);
        moonBody += float3(1.45, 0.72, 0.42) * rim * 0.65;
        col = lerp(col, moonBody, moonMask);
    }

    // Drifting storm clouds layered across sky and moon
    float cloudBand = fbm(float2(p.x * 2.1 + t * 0.032, p.y * 5.0 + 0.4));
    float cloudFine = fbm(float2(p.x * 4.4 - t * 0.021, p.y * 8.5 + 3.1));
    float clouds = smoothstep(0.36, 0.78, cloudBand * 0.72 + cloudFine * 0.38);
    float moonLit = exp(-md * 2.9);
    float3 cloudDark = float3(0.022, 0.014, 0.028);
    float3 cloudEdge = float3(0.65, 0.09, 0.10) * moonLit + float3(0.55, 0.68, 0.95) * lightning * 0.35;
    col = lerp(col, cloudDark + cloudEdge * (1.0 - clouds * 0.65), clouds * 0.72 * smoothstep(HORIZON_Y - 0.04, 0.34, p.y));

    // Storm lightning bolt
    float bolt = lightningBolt(p, t, lightning);
    col += float3(0.80, 0.90, 1.25) * bolt;
    col += float3(0.22, 0.28, 0.48) * lightning * 0.52;

    // Distant ridge silhouette
    float ridge = HORIZON_Y + 0.022 + 0.040 * fbm(float2(p.x * 2.4 + 1.2, 0.5)) + 0.035 * pow(abs(p.x) * 0.8, 1.5);
    float ridgeMask = smoothstep(ridge + 0.004, ridge - 0.004, p.y);
    float3 ridgeCol = float3(0.020, 0.014, 0.026) + float3(0.14, 0.022, 0.032) * moonLit;
    col = lerp(col, ridgeCol, ridgeMask);

    // Subtle flanking Torii gates
    float toriiL = toriiMask(p, float2(-0.56, HORIZON_Y + 0.002), 0.145);
    float toriiR = toriiMask(p, float2(0.58, HORIZON_Y + 0.002), 0.115);
    float torii = max(toriiL, toriiR);
    float3 toriiCol = float3(0.028, 0.012, 0.018) + float3(0.25, 0.04, 0.04) * moonLit + float3(0.22, 0.30, 0.50) * lightning * 0.35;
    col = lerp(col, toriiCol, torii);

    return col;
}

// Perspective wet stone rooftop floor with puddle reflections.
float3 renderFloor(float2 p, float t, float lightning, float frenzy, float bass) {
    float depth = max(HORIZON_Y - p.y, 0.004);
    float z = 0.26 / depth;
    float2 floorUv = float2(p.x * z * 0.92, z * 0.62);

    // Slate stone grid + mortar lines
    float2 tileId = floor(floorUv);
    float2 tileF = frac(floorUv);
    float mortar = smoothstep(0.035, 0.0, min(tileF.x, 1.0 - tileF.x))
                 + smoothstep(0.035, 0.0, min(tileF.y, 1.0 - tileF.y));
    mortar = saturate(mortar);
    float tileTone = lerp(0.75, 1.15, hash21(tileId));
    float stoneGrain = fbm(floorUv * 2.2) * 0.4 + 0.6;
    float3 baseStone = float3(0.028, 0.025, 0.040) * tileTone * stoneGrain;
    baseStone *= (1.0 - mortar * 0.55);

    // Rain puddle wetness & mirrored reflection
    float puddle = smoothstep(0.32, 0.72, fbm(floorUv * 0.52 + float2(3.2, -1.7)));
    float rippleWave = sin(length(frac(floorUv * 1.4 + 0.1 * floor(t * 2.0)) - 0.5) * 44.0 - t * 14.0);
    float rippleCell = hash21(floor(floorUv * 1.4 + floor(t * 2.0) * 1.37));
    float ripple = smoothstep(0.55, 0.98, rippleCell) * rippleWave
                 * exp(-length(frac(floorUv * 1.4) - 0.5) * 7.5);
    float2 reflP = float2(p.x + ripple * 0.012, HORIZON_Y + (HORIZON_Y - p.y) * 0.86 + ripple * 0.006);
    float3 refl = renderSky(reflP, t, lightning, frenzy, bass);

    // Soften reflection by distance and puddle mask
    float reflStrength = lerp(0.22, 0.64, puddle) * smoothstep(0.55, 0.0, depth * 1.15);
    float3 col = lerp(baseStone, refl * float3(0.95, 0.88, 0.98), reflStrength);

    // Moonlight specular streak across wet stone
    float specX = exp(-pow(p.x * 2.5, 2.0));
    float specGlint = smoothstep(0.45, 0.95, noise(floorUv * 5.0 + float2(0.0, t * 0.25)));
    col += float3(0.85, 0.18, 0.16) * specX * (0.14 + puddle * 0.18 + specGlint * 0.08) * smoothstep(0.0, 0.35, 1.0 - depth * 1.6);

    // Lightning bounce across wet tiles
    col += float3(0.26, 0.34, 0.56) * lightning * (0.28 + puddle * 0.32);

    // Subtle engraved circular courtyard seal around center
    float rArena = length(float2(p.x, (p.y + 0.10) * 1.75));
    float ring = exp(-pow(abs(rArena - 0.42) * 55.0, 2.0)) * 0.22
               + exp(-pow(abs(rArena - 0.24) * 70.0, 2.0)) * 0.12;
    col += lerp(float3(0.52, 0.09, 0.11), float3(1.1, 0.32, 0.16), frenzy) * ring * (0.45 + 0.55 * frenzy);

    // Horizon mist fade
    float fog = exp(-depth * 8.5);
    float3 fogCol = lerp(float3(0.14, 0.025, 0.04), float3(0.32, 0.38, 0.58), lightning * 0.65);
    col = lerp(col, fogCol, fog * 0.72);

    // Dark atmospheric perimeter vignette fog so 360° enemies emerge ominously
    float edgeDist = length(float2(p.x * 0.72, p.y + 0.10));
    float mist = smoothstep(0.48, 0.92, edgeDist) * (0.42 + 0.16 * fbm(p * 3.2 + float2(t * 0.14, 0.0)));
    col = lerp(col, float3(0.024, 0.012, 0.024), mist * 0.65);
    return col;
}

// Tapered crescent katana energy arc.
float3 evalSlash(float2 p, float4 s, float4 sm, float t) {
    float age = s.w;
    if (age >= 1.0) return float3(0.0, 0.0, 0.0);
    float2 q = p - s.xy;
    float r = length(q);
    float radius = sm.y;
    float halfSpan = sm.x;
    // Quick bounding early-out
    if (r > radius + 0.16 || r < max(radius - 0.22, 0.0)) return float3(0.0, 0.0, 0.0);

    float ang = atan2(q.y, q.x);
    float diff = wrapAngle(ang - s.z);
    float spanMask = 1.0 - smoothstep(halfSpan * 0.35, halfSpan, abs(diff));
    if (spanMask <= 0.001) return float3(0.0, 0.0, 0.0);

    float prog = saturate(age);
    float fade = (1.0 - prog) * (1.0 - prog * 0.65);
    float sweepR = radius * lerp(0.88, 1.08, prog);
    float thickness = lerp(0.048, 0.008, prog) * (0.35 + 0.85 * spanMask);
    // Razor inner leading edge + soft trailing energy smear
    float dRing = abs(r - sweepR);
    float brush = 0.75 + 0.35 * noise(float2(diff * 9.0, r * 28.0 - t * 6.0));
    float core = exp(-pow(dRing / max(thickness * 0.42, 0.003), 2.0));
    float glow = exp(-dRing / max(thickness * 2.2, 0.009)) * 0.65;
    float leadBoost = smoothstep(halfSpan * 0.75, 0.0, abs(diff)) * 0.5 + 0.5;

    float3 outerCol = float3(1.15, 0.08, 0.12); // crimson default
    if (sm.w > 1.5) {
        outerCol = float3(0.28, 0.82, 1.35); // idle auto-parry icy steel
    } else if (sm.w > 0.5) {
        outerCol = float3(1.45, 0.26, 0.10); // high-frenzy molten scarlet-gold
    }
    float3 innerCol = float3(1.65, 1.55, 1.48);
    float strength = sm.z * fade * spanMask * brush * leadBoost;
    return (outerCol * glow + innerCol * core * 1.15) * strength;
}

// Directional spark shower shooting away from a sliced enemy.
float3 evalSpark(float2 p, float4 sp) {
    float age = sp.w;
    if (age >= 1.0) return float3(0.0, 0.0, 0.0);
    float2 q = p - sp.xy;
    if (dot(q, q) > 0.09) return float3(0.0, 0.0, 0.0);
    float fade = 1.0 - age;
    float3 sum = float3(0.0, 0.0, 0.0);
    [unroll]
    for (int i = 0; i < 6; ++i) {
        float fi = float(i);
        float a = sp.z + (fi - 2.5) * 0.42 + (hash11(fi * 17.1 + sp.x * 11.3) - 0.5) * 0.4;
        float speed = 0.28 + 0.26 * hash11(fi * 29.7 + sp.y * 9.1);
        float2 dir = float2(cos(a), sin(a));
        float2 head = dir * (age * speed) + float2(0.0, -0.32 * age * age);
        float2 tail = dir * max(age * speed - 0.055 * fade, 0.0) + float2(0.0, -0.26 * age * age);
        float d = sdSegment(q, tail, head);
        float spark = exp(-d * 230.0) * fade;
        float3 col = lerp(float3(1.45, 0.22, 0.06), float3(1.8, 1.4, 0.65), fade);
        sum += col * spark;
    }
    return sum;
}

// Analytical capsule-bone stickman enemy (runner / horned brute / sliced split halves).
void drawEnemy(
    float2 p,
    float4 e,
    float4 meta,
    float lightning,
    inout float3 col
) {
    float kind = e.z;
    if (kind < 0.5) return;
    float sc = max(meta.z, 0.5);
    float2 rel = p - e.xy;
    // Tight early-out bounding box keeps distant pixels virtually free.
    float bound = (kind > 2.5) ? 0.24 * sc : 0.145 * sc;
    if (abs(rel.x) > bound || abs(rel.y) > bound) return;

    float faceX = (meta.x >= 0.0) ? 1.0 : -1.0;
    float phase = e.w;
    float deathT = (kind > 2.5) ? saturate(e.w) : 0.0;
    float alpha = (kind > 2.5) ? (1.0 - smoothstep(0.32, 1.0, deathT)) : 1.0;
    if (alpha <= 0.005) return;

    // Ground contact shadow
    if (kind < 2.5) {
        float sh = exp(-dot(float2(rel.x, (rel.y + 0.048 * sc) * 3.8), float2(rel.x, (rel.y + 0.048 * sc) * 3.8)) / (0.0012 * sc * sc));
        col *= (1.0 - sh * 0.52);
    }

    // For sliced/dying enemies, cleanly separate into two drifting halves along slice normal!
    float2 sliceDir = normalize(meta.xy + float2(1e-4, 0.0));
    float2 sliceNorm = float2(-sliceDir.y, sliceDir.x);
    float side = dot(rel, sliceNorm);
    float2 q = rel;
    float splitGlow = 0.0;
    if (kind > 2.5) {
        float sep = (0.012 + deathT * 0.068) * sc;
        q -= sliceNorm * ((side >= 0.0) ? sep : -sep);
        // Subtle gravity fall on lower half & upward drift on upper half
        q.y += ((side >= 0.0) ? -deathT * 0.025 : deathT * 0.032) * sc;
        float cutDist = abs(side);
        splitGlow = exp(-cutDist * 130.0) * (1.0 - deathT) * smoothstep(0.08 * sc, 0.0, abs(dot(rel, sliceDir)));
    }

    // Scale to canonical enemy rig space
    q = float2(q.x * faceX, q.y) / sc;
    bool isBrute = (kind > 1.5 && kind < 2.5);
    float stride = (kind < 2.5) ? sin(phase) : 0.4;
    float lean = isBrute ? 0.014 : 0.024;
    float torsoTopY = isBrute ? 0.034 : 0.028;
    float bodyThick = isBrute ? 0.013 : 0.0072;

    float2 hip = float2(0.0, -0.012);
    float2 neck = float2(lean, torsoTopY);
    float2 headPos = float2(lean + 0.004, torsoTopY + (isBrute ? 0.022 : 0.018));
    float2 footA = float2(0.026 * stride, -0.050);
    float2 footB = float2(-0.026 * stride, -0.050);
    float2 kneeA = lerp(hip, footA, 0.52) + float2(0.012, 0.008 * max(stride, 0.0));
    float2 kneeB = lerp(hip, footB, 0.52) + float2(0.010, 0.008 * max(-stride, 0.0));
    float2 handF = neck + float2(0.030, -0.008 - 0.008 * stride);
    float2 handB = neck + float2(-0.022, -0.014 + 0.006 * stride);

    float d = 1e4;
    // Head
    d = min(d, length(q - headPos) - (isBrute ? 0.016 : 0.0125));
    // Torso
    d = min(d, sdTaperedSeg(q, hip, neck, bodyThick * 0.85, bodyThick * 1.15));
    // Legs
    d = min(d, sdTaperedSeg(q, hip, kneeA, bodyThick * 0.72, bodyThick * 0.52));
    d = min(d, sdTaperedSeg(q, kneeA, footA, bodyThick * 0.52, bodyThick * 0.42));
    d = min(d, sdTaperedSeg(q, hip, kneeB, bodyThick * 0.72, bodyThick * 0.52));
    d = min(d, sdTaperedSeg(q, kneeB, footB, bodyThick * 0.52, bodyThick * 0.42));
    // Arms
    d = min(d, sdTaperedSeg(q, neck, handF, bodyThick * 0.62, bodyThick * 0.44));
    d = min(d, sdTaperedSeg(q, neck, handB, bodyThick * 0.56, bodyThick * 0.40));
    // Brute oni horns + armor shoulder pad
    if (isBrute) {
        d = min(d, sdTaperedSeg(q, headPos + float2(-0.008, 0.010), headPos + float2(-0.022, 0.032), 0.0045, 0.0012));
        d = min(d, sdTaperedSeg(q, headPos + float2(0.008, 0.010), headPos + float2(0.024, 0.030), 0.0045, 0.0012));
        d = min(d, sdTaperedSeg(q, neck + float2(-0.018, 0.002), neck + float2(0.018, 0.004), 0.009, 0.009));
    }

    // Enemy weapon blade
    float2 tip = handF + (isBrute ? float2(0.048, -0.026) : float2(0.042, 0.016));
    float dBlade = sdTaperedSeg(q, handF, tip, isBrute ? 0.0052 : 0.0022, 0.0008);

    float bodyMask = smoothstep(0.0028, -0.0008, d) * alpha;
    float rimMask = smoothstep(0.006, 0.0008, d) * (1.0 - smoothstep(0.0008, -0.0032, d)) * alpha;
    float bladeMask = smoothstep(0.0022, -0.0006, dBlade) * alpha;

    // Glowing menacing eyes
    float2 eyePos = headPos + float2(0.006, 0.002);
    float eye = exp(-dot(q - eyePos, q - eyePos) / (isBrute ? 0.000018 : 0.000013)) * alpha;

    // Telegraph / hit flash glow
    float telegraph = saturate(meta.w);
    float3 bodyCol = float3(0.014, 0.010, 0.018);
    float3 rimCol = lerp(float3(0.75, 0.14, 0.16), float3(0.82, 0.92, 1.35), lightning * 0.65);
    rimCol += float3(1.4, 0.52, 0.12) * telegraph;
    float3 bladeCol = lerp(float3(0.45, 0.42, 0.52), float3(1.4, 0.35, 0.12), telegraph);
    float3 eyeCol = isBrute ? float3(2.0, 0.65, 0.12) : float3(1.75, 0.14, 0.18);

    col = lerp(col, bodyCol + float3(0.35, 0.06, 0.08) * telegraph * 0.6, bodyMask);
    col += rimCol * rimMask * 0.85;
    col = lerp(col, bladeCol, bladeMask);
    col += eyeCol * eye;

    // Molten cut edge & sparks on sliced enemy
    if (splitGlow > 0.001) {
        col += lerp(float3(1.8, 0.25, 0.10), float3(2.2, 1.9, 1.5), splitGlow) * splitGlow * 1.4;
    }
    if (telegraph > 0.25 && kind < 2.5) {
        float warn = exp(-length(q - tip) * 32.0) * telegraph * 0.55;
        col += float3(1.5, 0.35, 0.10) * warn;
    }
}

// Hero Stickman Samurai with kasa hat, flowing crimson scarf, dual-handed katana, and frenzy aura.
void drawHero(
    float2 p,
    float t,
    float lightning,
    inout float3 col
) {
    float2 rel = p - hero.xy;
    float facing = hero.z;
    float dash = saturate(hero.w);
    float swing = saturate(hero_anim.x);
    float bladeAng = hero_anim.y;
    float frenzy = saturate(hero_anim.z);
    float flash = saturate(hero_anim.w);

    // Subtle ground contact shadow + frenzy wind ring
    float shD = dot(float2(rel.x, (rel.y + 0.062) * 3.6), float2(rel.x, (rel.y + 0.062) * 3.6));
    col *= (1.0 - exp(-shD / 0.0022) * 0.62);

    if (frenzy > 0.12) {
        float rFeet = length(float2(rel.x, (rel.y + 0.056) * 2.8));
        float auraRing = exp(-pow(abs(rFeet - (0.075 + 0.03 * sin(t * 9.0))) * 48.0, 2.0)) * frenzy;
        col += lerp(float3(1.0, 0.12, 0.16), float3(1.5, 0.55, 0.20), frenzy) * auraRing * 0.55;
    }

    if (abs(rel.x) > 0.28 || abs(rel.y) > 0.28) return;

    float faceX = (cos(facing) >= 0.0) ? 1.0 : -1.0;
    float2 q = float2(rel.x * faceX, rel.y);

    // Dynamic articulated pose (calm guard stance when idle, deep lean during dash-slash)
    float breath = sin(t * 3.1) * 0.003;
    float lean = lerp(0.008, 0.044, dash);
    float crouch = lerp(0.0, 0.012, dash);
    float2 hip = float2(-0.008 * dash, -0.014 - crouch + breath);
    float2 neck = float2(lean, 0.032 - crouch + breath);
    float2 headPos = float2(lean + 0.006, 0.052 - crouch + breath);

    float2 footF = float2(lerp(0.024, 0.046, dash), -0.062);
    float2 footB = float2(lerp(-0.024, -0.052, dash), -0.062);
    float2 kneeF = lerp(hip, footF, 0.52) + float2(0.014, 0.006);
    float2 kneeB = lerp(hip, footB, 0.52) + float2(-0.006, 0.008);

    // Flowing crimson scarf trailing behind hero neck
    float2 s0 = neck + float2(-0.008, 0.004);
    float scarfLen = lerp(0.055, 0.115, frenzy * 0.65 + dash * 0.35);
    float2 s1 = s0 + float2(-scarfLen * 0.35, -0.004 + sin(t * 10.0) * 0.008);
    float2 s2 = s0 + float2(-scarfLen * 0.72, -0.010 + sin(t * 10.0 - 1.4) * 0.014);
    float2 s3 = s0 + float2(-scarfLen, -0.004 + sin(t * 10.0 - 2.7) * 0.019);
    float dScarf = min(
        sdTaperedSeg(q, s0, s1, 0.0062, 0.0052),
        min(sdTaperedSeg(q, s1, s2, 0.0052, 0.0040), sdTaperedSeg(q, s2, s3, 0.0040, 0.0018))
    );
    float scarfMask = smoothstep(0.0022, -0.0008, dScarf);
    float3 scarfCol = float3(0.88, 0.07, 0.11) * (0.85 + 0.35 * frenzy + 0.3 * lightning);
    col = lerp(col, scarfCol, scarfMask);

    // Katana in world orientation (mirrors back cleanly using rel instead of q)
    float2 bladeDir = float2(cos(bladeAng), sin(bladeAng));
    float2 gripWorld = hero.xy + float2(faceX * (neck.x + 0.022), neck.y - 0.012);
    float2 pommel = gripWorld - bladeDir * 0.028;
    float2 tip = gripWorld + bladeDir * (0.115 + frenzy * 0.022);
    // Subtle katana curvature perpendicular to blade
    float2 bladeNorm = float2(-bladeDir.y, bladeDir.x);
    float2 midBlade = lerp(gripWorld, tip, 0.54) + bladeNorm * 0.008;
    float dBlade = min(sdTaperedSeg(p, gripWorld, midBlade, 0.0032, 0.0024), sdTaperedSeg(p, midBlade, tip, 0.0024, 0.0007));
    float dHilt = sdSegment(p, pommel, gripWorld) - 0.0028;
    float dGuard = sdSegment(p, gripWorld - bladeNorm * 0.009, gripWorld + bladeNorm * 0.009) - 0.0022;

    // Hands reach toward hilt
    float2 handTarget = float2((gripWorld.x - hero.x) * faceX, gripWorld.y - hero.y);
    float2 elbowF = lerp(neck, handTarget, 0.5) + float2(0.006, -0.012);

    float dBody = 1e4;
    dBody = min(dBody, length(q - headPos) - 0.0138);
    dBody = min(dBody, sdTaperedSeg(q, hip, neck, 0.0092, 0.0110));
    dBody = min(dBody, sdTaperedSeg(q, hip, kneeF, 0.0076, 0.0056));
    dBody = min(dBody, sdTaperedSeg(q, kneeF, footF, 0.0056, 0.0044));
    dBody = min(dBody, sdTaperedSeg(q, hip, kneeB, 0.0076, 0.0056));
    dBody = min(dBody, sdTaperedSeg(q, kneeB, footB, 0.0056, 0.0044));
    dBody = min(dBody, sdTaperedSeg(q, neck, elbowF, 0.0062, 0.0050));
    dBody = min(dBody, sdTaperedSeg(q, elbowF, handTarget, 0.0050, 0.0042));

    // Iconic wide conical Ronin Kasa hat
    float2 hatBaseL = headPos + float2(-0.044, 0.004);
    float2 hatBaseR = headPos + float2(0.046, 0.001);
    float2 hatApex = headPos + float2(0.002, 0.029);
    float dHat = min(sdTaperedSeg(q, hatBaseL, hatApex, 0.0038, 0.0045), sdTaperedSeg(q, hatBaseR, hatApex, 0.0038, 0.0045));
    // Fill hat interior
    float hatY = (q.y - (headPos.y + 0.002)) / 0.027;
    if (hatY >= 0.0 && hatY <= 1.0 && abs(q.x - (headPos.x + 0.001)) <= 0.044 * (1.0 - hatY)) {
        dHat = min(dHat, -0.002);
    }

    float bodyMask = smoothstep(0.0025, -0.0008, dBody);
    float hatMask = smoothstep(0.0025, -0.0008, dHat);
    float rimMask = smoothstep(0.0058, 0.0008, min(dBody, dHat)) * (1.0 - smoothstep(0.0008, -0.0030, min(dBody, dHat)));

    float3 heroBodyCol = float3(0.012, 0.010, 0.018);
    float3 heroRimCol = lerp(float3(1.15, 0.18, 0.22), float3(1.45, 0.90, 0.55), frenzy * 0.45 + flash * 0.4);
    heroRimCol += float3(0.85, 1.0, 1.45) * lightning * 0.7;

    col = lerp(col, heroBodyCol, max(bodyMask, hatMask));
    col += heroRimCol * rimMask * 1.05;

    // Katana edge glint & hilt
    float bladeMask = smoothstep(0.0022, -0.0006, dBlade);
    float hiltMask = smoothstep(0.0020, -0.0006, min(dHilt, dGuard));
    float3 steelCol = lerp(float3(0.85, 0.90, 1.05), float3(1.85, 1.65, 1.35), max(frenzy, swing));
    col = lerp(col, float3(0.14, 0.08, 0.09), hiltMask);
    col = lerp(col, steelCol, bladeMask);
    col += float3(1.45, 0.25, 0.22) * exp(-dBlade * 95.0) * (0.28 + 0.72 * max(frenzy, swing));

    // Fierce glowing samurai eye glint under hat brim
    float2 eyePos = headPos + float2(0.008, -0.002);
    float eye = exp(-dot(q - eyePos, q - eyePos) / 0.000010);
    col += lerp(float3(1.2, 0.22, 0.22), float3(2.2, 1.8, 1.1), frenzy) * eye * (0.65 + 0.55 * frenzy);
}

// ACES filmic tone mapping
float3 acesToneMap(float3 x) {
    const float a = 2.51;
    const float b = 0.03;
    const float c = 2.43;
    const float d = 0.59;
    const float e = 0.14;
    return saturate((x * (a * x + b)) / max(x * (c * x + d) + e, 1e-4));
}

float4 fs_main(Varyings input) : SV_Target {
    float2 uv = input.uv;
    float aspect = max(viewport.w, 0.5);
    float t = viewport.z;
    float bass = audio.x;
    float frenzy = saturate(hero_anim.z);
    float shockwave = saturate(camera.z);
    float lightning = saturate(camera.w);
    float impactFlash = saturate(hero_anim.w);

    // Normalized aspect-corrected arena coordinates: (0,0) center, +y UP
    float2 p = float2((uv.x - 0.5) * aspect, 0.5 - uv.y) - camera.xy;

    // Radial air-compression shockwave distortion on multi-kills / brute kills
    if (shockwave > 0.01) {
        float2 dHero = p - hero.xy;
        float dist = length(dHero) + 1e-4;
        float ringR = (1.0 - shockwave) * 0.78 + 0.08;
        float wave = exp(-pow((dist - ringR) * 18.0, 2.0)) * shockwave;
        p -= (dHero / dist) * wave * 0.022;
    }

    // Scene backdrop (sky/moon above horizon, wet reflective courtyard below)
    float3 col;
    if (p.y >= HORIZON_Y) {
        col = renderSky(p, t, lightning, frenzy, bass);
    } else {
        col = renderFloor(p, t, lightning, frenzy, bass);
    }
    // Crisp soft horizon seam glow
    float hSeam = exp(-abs(p.y - HORIZON_Y) * 42.0);
    col += float3(0.45, 0.07, 0.09) * hSeam * 0.35;

    // Draw enemies sorted behind/around hero
    [loop]
    for (int i = 0; i < 16; ++i) {
        drawEnemy(p, enemies[i], enemy_meta[i], lightning, col);
    }

    // Hero Stickman Samurai
    drawHero(p, t, lightning, col);

    // Active Katana Slash Energy Arcs
    float3 slashSum = float3(0.0, 0.0, 0.0);
    [loop]
    for (int j = 0; j < 8; ++j) {
        slashSum += evalSlash(p, slashes[j], slash_meta[j], t);
    }
    col += slashSum;

    // Directional Spark Showers
    float3 sparkSum = float3(0.0, 0.0, 0.0);
    [loop]
    for (int k = 0; k < 12; ++k) {
        sparkSum += evalSpark(p, sparks[k]);
    }
    col += sparkSum;

    // Slanted parallax rain catching moonlight & crimson combat glow
    float rainNear = rainLayer(p, t, 26.0, 14.5, 0.14);
    float rainFar = rainLayer(p + float2(3.1, 1.7), t, 46.0, 9.5, 0.11);
    float3 rainCol = float3(0.45, 0.42, 0.56)
                   + float3(0.55, 0.14, 0.16) * (0.4 + 0.6 * frenzy)
                   + float3(0.75, 0.88, 1.2) * lightning;
    col += rainCol * (rainNear * 0.18 + rainFar * 0.09);

    // Subtle glowing shockwave edge highlight
    if (shockwave > 0.02) {
        float dist = length(p - hero.xy);
        float ringR = (1.0 - shockwave) * 0.78 + 0.08;
        float ring = exp(-pow((dist - ringR) * 32.0, 2.0)) * shockwave;
        col += float3(1.25, 0.42, 0.30) * ring * 0.38;
    }

    // Brief subtle cursor glint (tiny katana focus spark) when cursor is active
    if (mouse.w > 0.5) {
        float cd = length(p - cursor_state.xy);
        float cGlow = exp(-cd * 105.0) * (0.18 + cursor_state.z * 0.65);
        col += float3(1.35, 0.38, 0.32) * cGlow;
    }

    // Subtle diegetic SDF Kill counter (top-right) and Combo badge (top-left)
    float aa = 1.5 / max(viewport.y, 1.0);
    int killCount = int(stats.x + 0.5);
    if (killCount > 0) {
        float hudK = renderNumber(p, float2(aspect * 0.46, 0.43), 0.019, killCount, aa);
        col += lerp(float3(0.78, 0.76, 0.86), float3(1.45, 0.42, 0.32), frenzy) * hudK * 0.52;
    }
    int comboCount = int(stats.y + 0.5);
    if (comboCount >= 2) {
        float pulse = 1.0 + 0.08 * sin(t * 18.0);
        float hudC = renderNumber(p, float2(-aspect * 0.38, 0.42), 0.024 * pulse, comboCount, aa);
        // Crisp tiny "x" multiplier mark to the left
        int digits = (comboCount >= 1000) ? 4 : (comboCount >= 100) ? 3 : (comboCount >= 10) ? 2 : 1;
        float2 xp = p - float2(-aspect * 0.38 - (float(digits) * 1.42 + 0.7) * 0.024 * pulse, 0.414);
        float dx = min(sdSegment(xp, float2(-0.010, -0.010), float2(0.010, 0.010)),
                       sdSegment(xp, float2(-0.010, 0.010), float2(0.010, -0.010))) - 0.0028;
        float xMask = smoothstep(aa + 0.001, -0.001, dx);
        col += float3(1.55, 0.34, 0.24) * max(hudC, xMask) * 0.72;
    }

    // Impact micro-flash on heavy kills
    col += float3(0.32, 0.05, 0.05) * impactFlash * 0.35;

    // Cinematic vignette
    float vig = 1.0 - smoothstep(0.38, 0.96, length(float2((uv.x - 0.5) * 1.15, (uv.y - 0.5) * 1.25)));
    col *= lerp(0.54, 1.0, vig);

    // Apply M7Wallpaper tint customization + ACES tone map + subtle dither
    col = acesToneMap(col * tint.rgb);
    float dither = (hash21(uv * viewport.xy + t) - 0.5) / 255.0;
    return float4(saturate(col + dither), 1.0);
}
