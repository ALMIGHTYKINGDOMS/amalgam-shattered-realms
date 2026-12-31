#version 440 core
// #extension GL_ARB_texture_storage : require

#include <constants.glsl>

#define LIGHTING_TYPE LIGHTING_TYPE_REFLECTION

#define LIGHTING_REFLECTION_KIND LIGHTING_REFLECTION_KIND_GLOSSY

#if (FLUID_MODE == FLUID_MODE_LOW)
    #define LIGHTING_TRANSPORT_MODE LIGHTING_TRANSPORT_MODE_IMPORTANCE
#elif (FLUID_MODE >= FLUID_MODE_MEDIUM)
    #define LIGHTING_TRANSPORT_MODE LIGHTING_TRANSPORT_MODE_RADIANCE
#endif

#define LIGHTING_DISTRIBUTION_SCHEME LIGHTING_DISTRIBUTION_SCHEME_MICROFACET

#define LIGHTING_DISTRIBUTION LIGHTING_DISTRIBUTION_BECKMANN

#define HAS_SHADOW_MAPS

#include <globals.glsl>
#include <random.glsl>

layout(location = 0) in vec3 f_pos;
layout(location = 1) flat in uint f_pos_norm;
layout(location = 3) in vec2 f_uv_pos;

layout(set = 2, binding = 0)
uniform texture2D t_col_light;
layout(set = 2, binding = 1)
uniform sampler s_col_light;
layout(set = 2, binding = 2)
uniform utexture2D t_kind;
layout(set = 2, binding = 3)
uniform sampler s_kind;

layout(set = 4, binding = 0)
uniform texture2D t_pbr_albedo;
layout(set = 4, binding = 1)
uniform sampler s_pbr_albedo;
layout(set = 4, binding = 2)
uniform texture2D t_pbr_normal;
layout(set = 4, binding = 3)
uniform sampler s_pbr_normal;
layout(set = 4, binding = 4)
uniform texture2D t_pbr_roughness;
layout(set = 4, binding = 5)
uniform sampler s_pbr_roughness;

layout (std140, set = 3, binding = 0)
uniform u_locals {
    mat4 model_mat;
    ivec4 atlas_offs;
    float load_time;
};

layout(location = 0) out vec4 tgt_color;
layout(location = 1) out uvec4 tgt_mat;

#include <sky.glsl>
#include <light.glsl>
#include <lod.glsl>

float vmin(vec2 v) {
    return min(v.x, v.y);
}

// Returns the PBR atlas tile index for the old 4x2 fallback atlas.
int pbr_family(uint kind, vec3 n, float world_z) {
    if (kind == BLOCK_SNOW || kind == BLOCK_ART_SNOW) return 4;
    if (kind == BLOCK_ICE) return 7;
    if (abs(n.z) < 0.55) return 2; // rock on slopes
    if (world_z < 2.0) return 3; // sand near water
    if (world_z > 180.0) return 4; // snow on peaks
    int h = int(fract(sin(float(kind & 0xFFu) * 12.9898) * 43758.5453) * 3.0);
    if (h == 0) return 1; // earth
    if (h == 1) return 5; // wood
    if (h == 2) return 6; // leaves
    return 0; // grass
}

// Overworld material layer indices for the 8x8 atlas. Keep in sync with
// MATERIALS in scripts/generate_overworld_textures.py.
#define OW_GRASS_TOP 0
#define OW_GRASS_SIDE 1
#define OW_DIRT 2
#define OW_COARSE_DIRT 3
#define OW_MUD 4
#define OW_CLAY 5
#define OW_SAND 6
#define OW_SAND_DESERT 7
#define OW_GRAVEL 8
#define OW_WATER_EDGE 9
#define OW_MOSS 10
#define OW_STONE 11
#define OW_STONE_DARK 12
#define OW_STONE_COLD 13
#define OW_STONE_WARM 14
#define OW_STONE_DEEP 15
#define OW_WEAK_ROCK 16
#define OW_GLOWING_ROCK 17
#define OW_GRANITE 18
#define OW_OBSIDIAN 19
#define OW_COBBLE 20
#define OW_STONE_MOSSY 21
#define OW_STONE_BRICKS 22
#define OW_BRICKS 23
#define OW_PLASTER 24
#define OW_ROOF_TILES 25
#define OW_THATCH 26
#define OW_STRAW 27
#define OW_HAY 28
#define OW_WATTLE 29
#define OW_SNOW 30
#define OW_SNOW_PACKED 31
#define OW_ICE 32
#define OW_LOG_OAK 33
#define OW_LOG_PINE 34
#define OW_LOG_BIRCH 35
#define OW_LOG_PALM 36
#define OW_LOG_ACACIA 37
#define OW_LOG_REDWOOD 38
#define OW_LOG_FROSTPINE 39
#define OW_LOG_DEAD 40
#define OW_PLANKS_OAK 41
#define OW_PLANKS_DARK 42
#define OW_PLANKS_LIGHT 43
#define OW_LEAVES_OAK 44
#define OW_LEAVES_PINE 45
#define OW_LEAVES_PALM 46
#define OW_LEAVES_CHERRY 47
#define OW_LEAVES_AUTUMN 48
#define OW_LEAVES_FROSTPINE 49
#define OW_LEAVES_MANGROVE 50
#define OW_GLOWING_MUSHROOM 51
#define OW_ORE_COAL 52
#define OW_ORE_COPPER 53
#define OW_ORE_IRON 54
#define OW_ORE_TIN 55
#define OW_ORE_SILVER 56
#define OW_ORE_GOLD 57
#define OW_ORE_COBALT 58
#define OW_ORE_VELORITE 59
#define OW_ORE_LODESTONE 60
#define OW_ORE_BLOODSTONE 61
#define OW_GEM_AMETHYST 62
#define OW_GEM_RUBY 63

// Pick a stable extra variant from the block colour.
int overworld_pick(uint kind, vec3 raw_col, int first, int count) {
    float h = fract(sin(dot(raw_col, vec3(127.1, 311.7, 74.7)) + float(kind) * 0.37) * 43758.5453);
    int idx = int(h * float(count));
    if (idx < 0) idx = 0;
    if (idx >= count) idx = count - 1;
    return first + idx;
}

// Pick the overworld material layer for a terrain block from its kind, face
// normal and raw block colour. Realm block kinds are not changed here.
int overworld_layer(uint kind, vec3 n, vec3 raw_col, float world_z) {
    vec3 c = pow(max(raw_col, vec3(0.0001)), vec3(1.0 / 2.2));
    float luma = dot(c, vec3(0.299, 0.587, 0.114));
    bool top = n.z > 0.5;
    if (kind == 0x20u) { // Grass
        if (n.z < -0.5) return OW_DIRT;
        return top ? OW_GRASS_TOP : OW_GRASS_SIDE;
    }
    if (kind == 0x30u) { // Earth
        if (world_z < 1.5) return OW_MUD;
        if (c.r > c.b * 1.75 && luma > 0.52) return OW_CLAY;
        return overworld_pick(kind, raw_col, OW_DIRT, 2) == OW_DIRT ? OW_DIRT : OW_COARSE_DIRT;
    }
    if (kind == 0x31u) { // Sand
        if (world_z < 2.5) return OW_WATER_EDGE;
        if (c.r - c.b > 0.27 && c.r > 0.5) return OW_SAND_DESERT;
        return OW_SAND;
    }
    if (kind == BLOCK_SNOW) return OW_SNOW;
    if (kind == BLOCK_ART_SNOW) return OW_SNOW_PACKED;
    if (kind == BLOCK_ICE) return OW_ICE;
    if (kind == 0x42u) return OW_GLOWING_MUSHROOM;
    if (kind == 0x13u || kind == 0x14u) return OW_GLOWING_ROCK;
    if (kind == 0x11u) return OW_WEAK_ROCK;
    if (kind == 0x10u) { // Rock
        if (luma < 0.30) return OW_STONE_DARK;
        if (c.b > c.r * 1.07) return OW_STONE_COLD;
        if (c.r > c.b * 1.16) return OW_STONE_WARM;
        if (world_z < 10.0) return OW_STONE_DEEP;
        return luma > 0.60 ? OW_GRANITE : OW_STONE;
    }
    if (kind == 0x40u) { // Wood: logs and planks
        if (luma > 0.62) return OW_LOG_BIRCH;
        if (c.r > 0.36 && c.r > c.b * 1.7 && c.g < c.r * 0.62) {
            if (luma < 0.28) return OW_LOG_OAK;
            return c.b < 0.14 && c.r > 0.42 ? OW_LOG_REDWOOD : OW_LOG_PINE;
        }
        if (luma < 0.30) return OW_LOG_OAK;
        if (c.b > 0.22) return OW_LOG_FROSTPINE;
        if (luma > 0.5) return OW_PLANKS_LIGHT;
        if (luma > 0.33) return OW_PLANKS_OAK;
        return OW_PLANKS_DARK;
    }
    if (kind == 0x41u || kind == 0x44u) { // Leaves
        if (c.r > c.g * 1.02 && c.r > c.b * 1.1) return luma > 0.5 ? OW_LEAVES_CHERRY : OW_LEAVES_AUTUMN;
        if (c.b > c.g * 0.95) return OW_LEAVES_FROSTPINE;
        if (c.g > c.r * 1.35) {
            if (luma > 0.42) return OW_LEAVES_PALM;
            if (c.b > 0.28) return OW_LEAVES_PINE;
            return OW_LEAVES_OAK;
        }
        if (c.b > c.r && c.g > c.r) return OW_LEAVES_PINE;
        return luma > 0.36 ? OW_LEAVES_MANGROVE : OW_LEAVES_OAK;
    }
    if (kind == 0x50u || kind == 0x51u) return OW_STONE_DARK; // realm kinds kept neutral here
    if (kind == 0xFEu) { // Misc structure blocks: bricks, plaster, roof, wattle
        if (luma > 0.66) return OW_PLASTER;
        if (c.r > c.b * 1.25 && c.r > c.g * 1.08) return OW_BRICKS;
        if (c.b > c.r * 1.15) return OW_ROOF_TILES;
        int h = overworld_pick(kind, raw_col, 0, 4);
        if (h == 0) return OW_STONE_BRICKS;
        if (h == 1) return OW_COBBLE;
        if (h == 2) return OW_ROOF_TILES;
        return OW_WATTLE;
    }
    return OW_STONE;
}

void main() {
    // First 3 normals are negative, next 3 are positive
    const vec3 normals[8] = vec3[](vec3(-1,0,0), vec3(1,0,0), vec3(0,-1,0), vec3(0,1,0), vec3(0,0,-1), vec3(0,0,1), vec3(0,0,0), vec3(0,0,0));

    vec2 f_uv_pos = f_uv_pos + atlas_offs.xy;
    float f_light, f_glow, f_ao, f_sky_exposure;
    uint f_kind;
    vec3 f_col = greedy_extract_col_light_kind_terrain(t_col_light, s_col_light, t_kind, f_uv_pos, f_light, f_glow, f_ao, f_sky_exposure, f_kind);

    uint f_mat = MAT_BLOCK;

#ifdef EXPERIMENTAL_BAREMINIMUM
    tgt_color = vec4(simple_lighting(f_pos.xyz, f_col, f_light), 1);
#else

    vec3 face_norm = normals[(f_pos_norm >> 29) & 0x7u];
    vec3 f_norm = face_norm;
    float pbr_roughness = 0.7;

#ifdef LOOK_MODE_REALISTIC
    vec3 pbr_world = f_pos + focus_off.xyz;
    ivec2 pbr_size = textureSize(sampler2D(t_pbr_albedo, s_pbr_albedo), 0);
    int pbr_layer;
    vec2 pbr_uv;
    if (pbr_size.x < 512) {
        // Old 8-family fallback pack (4x2 atlas, 64px tiles).
        pbr_layer = pbr_family(f_kind, f_norm, pbr_world.z);
        vec2 pbr_tile = fract(pbr_world.xz * 0.125);
        if (abs(f_norm.x) > 0.5) pbr_tile = fract(pbr_world.yz * 0.125);
        pbr_uv = (vec2(float(pbr_layer % 4), float(pbr_layer / 4)) + pbr_tile) * vec2(0.25, 0.5);
    } else {
        // Overworld pack: 8x8 atlas of 512px tiles with 4px wrapped padding.
        pbr_layer = overworld_layer(f_kind, f_norm, f_col, pbr_world.z);
        vec2 pbr_tile = fract(pbr_world.xz);
        if (abs(f_norm.x) > 0.5) pbr_tile = fract(pbr_world.yz);
        else if (abs(f_norm.y) > 0.5) pbr_tile = fract(pbr_world.xz);
        else pbr_tile = fract(pbr_world.xy);
        float slot_px = float(pbr_size.x) / 8.0;
        float pad = 4.0 / slot_px;
        vec2 cell = vec2(float(pbr_layer % 8), float(pbr_layer / 8));
        pbr_uv = (cell + pad + pbr_tile * (1.0 - 2.0 * pad)) / 8.0;
    }
    vec3 pbr_albedo = texture(sampler2D(t_pbr_albedo, s_pbr_albedo), pbr_uv).rgb;
    vec3 pbr_normal_sample = texture(sampler2D(t_pbr_normal, s_pbr_normal), pbr_uv).rgb * 2.0 - 1.0;
    pbr_roughness = texture(sampler2D(t_pbr_roughness, s_pbr_roughness), pbr_uv).r;
    f_col = mix(f_col, pbr_albedo * (0.5 + 0.5 * sqrt(max(f_col, vec3(0.0)))), 0.8);
    if (abs(f_norm.z) > 0.5) {
        f_norm = normalize(f_norm + vec3(pbr_normal_sample.xy * 0.55, 0.0));
    } else {
        f_norm = normalize(f_norm + vec3(0.0, pbr_normal_sample.xy * 0.55));
    }
#endif

    #ifdef EXPERIMENTAL_BRICKLOREN
        vec3 pos = f_pos + focus_off.xyz;
        const vec3 bk_sz = vec3(2, 2, 2);
        vec3 sz = vec3(1.0 + mod(floor(pos.z * bk_sz.z + floor(pos.x) + floor(pos.y) - 0.01), 2.0) * (bk_sz.x - 1), 1.0 + mod(floor(pos.z * bk_sz.z + floor(pos.x) + floor(pos.y) + 0.99), 2.0) * (bk_sz.y - 1), bk_sz.z);
        vec3 fp = pos * sz;
        vec3 clamped = min(floor(fp.xyz) + 1.0 - 0.07 * sz, max(floor(fp.xyz) - 0.07 * sz, fp.xyz));
        f_norm.xyz += (fp.xyz - clamped) * 5.0 * sign(1.0 - f_norm) * max(1.0 - length(f_pos - cam_pos.xyz) / 64.0, 0);
        f_norm = normalize(f_norm);
        f_col /= 1.0 + length((fp - clamped) * sign(1.0 - f_norm)) * 2;
    #endif

    // Whether this face is facing fluid or not.
    bool faces_fluid = bool((f_pos_norm >> 28) & 0x1u);

    vec3 cam_to_frag = normalize(f_pos - cam_pos.xyz);
    vec3 view_dir = -cam_to_frag;

#if (SHADOW_MODE == SHADOW_MODE_CHEAP || SHADOW_MODE == SHADOW_MODE_MAP || FLUID_MODE >= FLUID_MODE_MEDIUM)
    float f_alt = alt_at(f_pos.xy);
#elif (SHADOW_MODE == SHADOW_MODE_NONE || FLUID_MODE == FLUID_MODE_LOW)
    float f_alt = f_pos.z;
#endif

    float alpha = 1.0;
    // TODO: Possibly angle with water surface into account?  Since we can basically assume it's horizontal.
    const float n2 = 1.5;
    const float R_s2s0 = pow(abs((1.0 - n2) / (1.0 + n2)), 2);
    const float R_s1s0 = pow(abs((1.3325 - n2) / (1.3325 + n2)), 2);
    const float R_s2s1 = pow(abs((1.0 - 1.3325) / (1.0 + 1.3325)), 2);
    const float R_s1s2 = pow(abs((1.3325 - 1.0) / (1.3325 + 1.0)), 2);
    float fluid_alt = max(f_pos.z + 1, floor(f_alt + 1));
    float R_s = faces_fluid ? mix(R_s2s1 * R_s1s0, R_s1s0, medium.x) : mix(R_s2s0, R_s1s2 * R_s2s0, medium.x);

    vec3 k_a = vec3(1.0);
    vec3 k_d = vec3(1.0);
    vec3 k_s = vec3(R_s);
#ifdef LOOK_MODE_REALISTIC
    k_s *= mix(1.0, 1.0 - pbr_roughness, 0.65);
#endif

    float f_alpha = 1.0;
    #ifdef RAIN_ENABLED
        #if (REFLECTION_MODE >= REFLECTION_MODE_MEDIUM)
            if (rain_density > 0 && !faces_fluid && f_norm.z > 0.5) {
                vec3 pos = f_pos + focus_off.xyz;
                vec3 drop_density = vec3(2, 2, 2);
                vec3 drop_pos = pos + vec3(pos.zz, 0) + vec3(0, 0, -tick.x * 1.0);
                drop_pos.z += noise_2d(floor(drop_pos.xy * drop_density.xy) * 13.1) * 10;
                vec2 cell2d = floor(drop_pos.xy * drop_density.xy);
                drop_pos.z *= 0.5 + hash_fast(uvec3(cell2d, 0));
                vec3 cell = vec3(cell2d, floor(drop_pos.z * drop_density.z));

                #if (REFLECTION_MODE >= REFLECTION_MODE_HIGH)
                    float puddle = clamp((noise_2d((f_pos.xy + focus_off.xy + vec2(0.1, 0)) * 0.02) - 0.5) * 20.0, 0.0, 1.0)
                        * min(rain_density * 10.0, 1.0)
                        * clamp((f_sky_exposure - 0.95) * 50.0, 0.0, 1.0);
                #else
                    const float puddle = 1.0;
                #endif

                #if (REFLECTION_MODE >= REFLECTION_MODE_HIGH)
                    if (puddle > 0.0) {
                        f_alpha = puddle * 0.2 * max(1.0 + cam_to_frag.z, 0.3);
                        #ifdef EXPERIMENTAL_PUDDLEDETAILS
                            float t0 = sin(tick_loop(2.0 * PI, 8.0, f_pos.x * 3));
                            float t1 = sin(tick_loop(2.0 * PI, 3.5, -f_pos.x * 6));
                            float h = (noise_2d((f_pos.xy + focus_off.xy) * 0.3) - 0.5) * t0
                                + (noise_2d((f_pos.xy + focus_off.xy) * 0.6) - 0.5) * t1;
                            float hx = (noise_2d((f_pos.xy + focus_off.xy + vec2(0.1, 0)) * 0.3) - 0.5) * t0
                                + (noise_2d((f_pos.xy + focus_off.xy + vec2(0.1, 0)) * 0.6) - 0.5) * t1;
                            float hy = (noise_2d((f_pos.xy + focus_off.xy + vec2(0, 0.1)) * 0.3) - 0.5) * t0
                                + (noise_2d((f_pos.xy + focus_off.xy + vec2(0, 0.1)) * 0.6) - 0.5) * t1;
                            f_norm.xy += mix(vec2(0), vec2(h - hx, h - hy) / 0.1 * 0.03, puddle);
                        #endif
                        alpha = mix(1.0, 0.2, puddle);
                        f_col.rgb *= mix(1.0, 0.7, puddle);
                        k_s = mix(k_s, vec3(0.7, 0.7, 1.0), puddle);
                        f_mat = MAT_PUDDLE;
                    }
                #endif

                if (rain_occlusion_at(f_pos.xyz + vec3(0, 0, 0.25)) > 0.5) {
                    if (fract(hash(fract(vec4(cell, 0) * 0.01))) < rain_density * 2.0) {
                        vec3 off = vec3(hash_fast(uvec3(cell * 13)), hash_fast(uvec3(cell * 5)), 0);
                        vec3 near_cell = (cell + 0.5 + (off - 0.5) * 0.5) / drop_density;

                        float dist = length((drop_pos - near_cell) * vec3(1, 1, 0.5));
                        float drop_rad = 0.075 + puddle * 0.05;
                        float distort = max(1.0 - abs(dist - drop_rad) * 100, 0) * 1.5 * max(drop_pos.z - near_cell.z, 0);
                        k_a += distort;
                        k_d += distort;
                        k_s += distort;

                        f_norm.xy += (drop_pos - near_cell).xy
                            * max(1.0 - abs(dist - drop_rad) * 30, 0)
                            * 500.0
                            * max(drop_pos.z - near_cell.z, 0)
                            * sign(dist - drop_rad)
                            * max(drop_pos.z - near_cell.z, 0);
                    }
                }
            }
        #endif
    #endif

    #if (REFLECTION_MODE >= REFLECTION_MODE_MEDIUM)
    // Reflections on ice
    if (f_kind == BLOCK_ICE && f_norm.z == 1.0) {
        f_alpha = min(f_alpha, 0.3);
        k_s = mix(k_s, vec3(0.7, 0.7, 1.0), 0.5);
    }
    #endif

#if (SHADOW_MODE == SHADOW_MODE_CHEAP || SHADOW_MODE == SHADOW_MODE_MAP)
    vec4 f_shadow = textureMaybeBicubic(t_horizon, s_horizon, pos_to_tex(f_pos.xy));
    float sun_shade_frac = horizon_at2(f_shadow, f_alt, f_pos, sun_dir);
#elif (SHADOW_MODE == SHADOW_MODE_NONE)
    float sun_shade_frac = 1.0;
#endif
    float moon_shade_frac = 1.0;

    DirectionalLight sun_info = get_sun_info(sun_dir, sun_shade_frac, /*sun_pos*/f_pos);
    DirectionalLight moon_info = get_moon_info(moon_dir, moon_shade_frac/*, light_pos*/);

    #ifdef EXPERIMENTAL_DIRECTIONALSHADOWMAPTEXELGRID
        float offset_scale = 0.5;
        vec3 offset_one = dFdx(f_pos) * offset_scale;
        vec3 offset_two = dFdy(f_pos) * offset_scale;
        vec3 one_up = f_pos + offset_one;
        vec3 one_down = f_pos - offset_one;
        vec3 two_up = f_pos + offset_two;
        vec3 two_down = f_pos - offset_two;

        // Adjust this to change the size of the grid cells relative to the
        // number of shadow texels
        float grid_cell_to_texel_ratio = 32.0;

        vec2 shadowTexSize = textureSize(sampler2DShadow(t_directed_shadow_maps, s_directed_shadow_maps), 0) / grid_cell_to_texel_ratio;

        vec4 one_up_shadow_tex = texture_mat * vec4(one_up, 1.0);
        vec2 oust_snap = floor(one_up_shadow_tex.xy * shadowTexSize / one_up_shadow_tex.w);
        vec4 one_down_shadow_tex = texture_mat * vec4(one_down, 1.0);
        vec2 odst_snap = floor(one_down_shadow_tex.xy * shadowTexSize / one_down_shadow_tex.w);
        vec4 two_up_shadow_tex = texture_mat * vec4(two_up, 1.0);
        vec2 tust_snap = floor(two_up_shadow_tex.xy * shadowTexSize / two_up_shadow_tex.w);
        vec4 two_down_shadow_tex = texture_mat * vec4(two_down, 1.0);
        vec2 tdst_snap = floor(two_down_shadow_tex.xy * shadowTexSize / two_down_shadow_tex.w);
        float border = length(max(abs(oust_snap - odst_snap), abs(tust_snap - tdst_snap)));

        if (border != 0.0) {
            tgt_color = vec4(vec3(0.0, 0.7, 0.2), 1.0);
            return;
        }
    #endif

    float max_light = 0.0;

    // Compute attenuation due to water from the camera.
    vec3 mu = faces_fluid ? MU_WATER : vec3(0.0);
    // NOTE: Default intersection point is camera position, meaning if we fail to intersect we assume the whole camera is in water.
    // Computing light attenuation from water.
    vec3 cam_attenuation = compute_attenuation_point(f_pos, -view_dir, mu, fluid_alt, cam_pos.xyz);

    // Prevent the sky affecting light when underground
    float not_underground = clamp((f_pos.z - f_alt) / 128.0 + 1.0, 0.0, 1.0);

    // To account for prior saturation
    #if (FLUID_MODE == FLUID_MODE_LOW)
        f_light = f_light * sqrt(f_light);
    #else
        f_light = faces_fluid ? not_underground : f_light * sqrt(f_light);
    #endif

    vec3 emitted_light = vec3(1.0);
    vec3 reflected_light = vec3(1.0);

    float sun_diffuse = get_sun_diffuse2(sun_info, moon_info, f_norm, view_dir, f_pos, mu, cam_attenuation, fluid_alt, k_a/* * (shade_frac * 0.5 + light_frac * 0.5)*/, k_d, k_s, alpha, f_norm, 1.0, emitted_light, reflected_light);
    max_light += sun_diffuse;

    emitted_light *= f_light;
    reflected_light *= f_light;
    max_light *= f_light;

    // TODO: Apply AO after this
    vec3 glow = glow_light(f_pos) * (pow(f_glow, 3) * 5 + pow(f_glow, 2.0) * 2) * pow(max(dot(face_norm, f_norm), 0), 2);
    reflected_light += glow * cam_attenuation;

    max_light += lights_at(f_pos, f_norm, view_dir, mu, cam_attenuation, fluid_alt, k_a, k_d, k_s, alpha, f_norm, 1.0, emitted_light, reflected_light);

    emitted_light *= mix(1.0, f_ao, 0.5);
    reflected_light *= mix(1.0, f_ao, 0.5);

    float point_shadow = shadow_at(f_pos, f_norm);
    reflected_light *= point_shadow;
    emitted_light *= point_shadow;

    #ifndef EXPERIMENTAL_NOCAUSTICS
        #if (FLUID_MODE >= FLUID_MODE_MEDIUM)
            if (faces_fluid) {
                vec3 wpos = f_pos + vec3(focus_off.xy, 0);
                vec3 spos = (wpos + (fluid_alt - wpos.z) * vec3(sun_dir.xy, 0)) * 0.25;
                reflected_light += caustics(spos.xy * 1.0, tick.x * 0.5)
                    * 3
                    / (1.0 + pow(abs(fluid_alt - wpos.z) * 0.075, 2))
                    * cam_attenuation
                    * max(dot(f_norm, -sun_dir.xyz), 0)
                    * sun_diffuse
                    * sun_info.shadow
                    * f_light;
            }
        #endif
    #endif

    vec3 f_chunk_pos = f_pos - (model_mat[3].xyz - focus_off.xyz);
    #ifdef EXPERIMENTAL_NONOISE
        float noise = 0.0;
    #else
        #ifdef EXPERIMENTAL_BRICKLOREN
            float noise = hash(vec4(floor(clamped), 0)) * 2 + hash(vec4(floor(clamped * 27 / sz), 0)) * 0.5;
        #else
            float noise = hash(vec4(floor(f_chunk_pos * 3.0 - f_norm * 0.5), 0));//0.005/* - 0.01*/;
        #endif
    #endif

    const float A = 0.055;
    const float W_INV = 1 / (1 + A);
    const float W_2 = W_INV * W_INV;
    const float NOISE_FACTOR = 0.015;
    vec3 noise_delta = (sqrt(f_col) * W_INV + noise * NOISE_FACTOR);
    vec3 col = noise_delta * noise_delta * W_2;
    vec3 surf_color = illuminate(max_light, view_dir, col * emitted_light, col * reflected_light);
    #ifdef EXPERIMENTAL_SNOWGLITTER
    if (f_kind == BLOCK_SNOW || f_kind == BLOCK_ART_SNOW) {
        float cam_distance = distance(cam_pos.xyz, f_pos);
        vec3 pos = f_pos + focus_off.xyz;

        float map = max(noise_3d(pos), 0.0);

        vec4 lpos = vec4(floor(pos * 35.0), 0.0);

        vec3 n = normalize(vec3(hash(lpos + 128), hash(lpos - 435), hash(lpos + 982)));

        float s = pow(abs(dot(n, view_dir)), 4.0);

        surf_color += pow(map * s, 10.0) * 5.0 / max(1.0, cam_distance * 0.5);
    }
    #endif

    float f_select = (select_pos.w > 0 && select_pos.xyz == floor(f_pos - f_norm * 0.5)) ? 1.0 : 0.0;
    surf_color += f_select * (surf_color + 0.1) * vec3(0.5, 0.5, 0.5);
    
    #ifdef EXPERIMENTAL_SHOWCHUNKBORDERS
    float border_scale = 0.0001 * distance(cam_pos.xyz, f_pos);
    if (vmin(fract((f_pos.xy + focus_off.xy) / 32.0 + 1024) - border_scale * 0.5) < border_scale && f_norm.z > 0.5) {
        surf_color = vec3(1.0, 0.0, 0.0);
    }
    #endif

    tgt_color = vec4(surf_color, f_alpha);
    tgt_mat = uvec4(uvec3((f_norm + 1.0) * 127.0), f_mat);
#endif
}
