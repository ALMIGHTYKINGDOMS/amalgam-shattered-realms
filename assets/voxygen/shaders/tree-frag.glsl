#version 440 core

#include <constants.glsl>

#define LIGHTING_TYPE LIGHTING_TYPE_REFLECTION
#define LIGHTING_REFLECTION_KIND LIGHTING_REFLECTION_KIND_GLOSSY
#define LIGHTING_TRANSPORT_MODE LIGHTING_TRANSPORT_MODE_IMPORTANCE
#define LIGHTING_DISTRIBUTION_SCHEME LIGHTING_DISTRIBUTION_SCHEME_MICROFACET
#define LIGHTING_DISTRIBUTION LIGHTING_DISTRIBUTION_BECKMANN

#include <globals.glsl>

layout(location = 0) in vec3 f_pos;
layout(location = 1) in vec2 f_uv;
layout(location = 2) flat in uint f_layer;
layout(location = 3) flat in float f_light;

layout(set = 2, binding = 0)
uniform texture2D t_tree_leaf;
layout(set = 2, binding = 1)
uniform sampler s_tree_leaf;
layout(set = 2, binding = 2)
uniform texture2D t_tree_bark;
layout(set = 2, binding = 3)
uniform sampler s_tree_bark;

layout(location = 0) out vec4 tgt_color;
layout(location = 1) out uvec4 tgt_mat;

#include <sky.glsl>
#include <light.glsl>
#include <lod.glsl>

const uint LEAF_LAYERS = 4u;
const float TREE_ATLAS_COLS = 2.0;
const float TREE_ATLAS_ROWS = 2.0;

vec2 atlas_uv(uint slot, vec2 uv) {
    vec2 cell = vec2(float(slot % uint(TREE_ATLAS_COLS)), float(slot / uint(TREE_ATLAS_COLS)));
    vec2 inset = vec2(0.005);
    return (cell + inset + uv * (1.0 - inset * 2.0)) / vec2(TREE_ATLAS_COLS, TREE_ATLAS_ROWS);
}

void main() {
    vec4 albedo;
    if (f_layer < LEAF_LAYERS) {
        albedo = texture(sampler2D(t_tree_leaf, s_tree_leaf), atlas_uv(f_layer, f_uv));
    } else {
        albedo = texture(sampler2D(t_tree_bark, s_tree_bark), atlas_uv(f_layer - LEAF_LAYERS, f_uv));
    }

    // Alpha cut, like the terrain material cutout.
    if (albedo.a < 0.45) {
        discard;
    }

#ifdef EXPERIMENTAL_BAREMINIMUM
    tgt_color = vec4(simple_lighting(f_pos.xyz, albedo.rgb * f_light, 1.0), 1.0);
    tgt_mat = uvec4(uvec3(0.5, 0.5, 1.0) * 255.0, MAT_FIGURE);
    return;
#endif

    // Geometric normal of the two-sided card, flipped to face the camera.
    vec3 f_norm = normalize(cross(dFdx(f_pos), dFdy(f_pos)));
    vec3 cam_to_frag = normalize(f_pos - cam_pos.xyz);
    vec3 view_dir = -cam_to_frag;
    if (dot(f_norm, view_dir) < 0.0) {
        f_norm = -f_norm;
    }

#if (SHADOW_MODE == SHADOW_MODE_CHEAP || SHADOW_MODE == SHADOW_MODE_MAP || FLUID_MODE >= FLUID_MODE_MEDIUM)
    float f_alt = alt_at(f_pos.xy);
#else
    float f_alt = f_pos.z;
#endif

#if (SHADOW_MODE == SHADOW_MODE_CHEAP || SHADOW_MODE == SHADOW_MODE_MAP)
    vec4 f_shadow = textureMaybeBicubic(t_horizon, s_horizon, pos_to_tex(f_pos.xy));
    float sun_shade_frac = horizon_at2(f_shadow, f_alt, f_pos, sun_dir);
#else
    float sun_shade_frac = 1.0;
#endif
    float moon_shade_frac = 1.0;

    DirectionalLight sun_info = get_sun_info(sun_dir, sun_shade_frac, f_pos);
    DirectionalLight moon_info = get_moon_info(moon_dir, moon_shade_frac);

    vec3 surf_color = albedo.rgb * f_light;
    float alpha = 1.0;

    vec3 k_a = vec3(1.0);
    vec3 k_d = vec3(1.0);
    vec3 k_s = vec3(0.02);

    vec3 emitted_light = vec3(1.0);
    vec3 reflected_light = vec3(1.0);
    float max_light = 0.0;

    vec3 cam_attenuation = vec3(1.0);
    float fluid_alt = max(f_pos.z + 1.0, floor(f_alt + 1.0));
    vec3 mu = medium.x == MEDIUM_WATER ? MU_WATER : vec3(0.0);

    max_light += get_sun_diffuse2(
        sun_info,
        moon_info,
        f_norm,
        view_dir,
        f_pos,
        mu,
        cam_attenuation,
        fluid_alt,
        k_a,
        k_d,
        k_s,
        alpha,
        f_norm,
        1.0,
        emitted_light,
        reflected_light
    );

    max_light += lights_at(
        f_pos,
        f_norm,
        view_dir,
        mu,
        cam_attenuation,
        fluid_alt,
        k_a,
        k_d,
        k_s,
        alpha,
        f_norm,
        1.0,
        emitted_light,
        reflected_light
    );

    float point_shadow = shadow_at(f_pos, f_norm);
    reflected_light *= point_shadow;
    emitted_light *= point_shadow;

    surf_color = illuminate(max_light, view_dir, surf_color * emitted_light, surf_color * reflected_light);

    // Atmospheric fog, matching the sky distance fade other passes use.
    float fog_level = fog(f_pos, focus_pos.xyz, medium.x);
    vec3 fog_col = get_sky_color(normalize(f_pos), cam_pos.xyz, f_pos + focus_off.xyz, 0.125, false, 1.0, true, 1.0);
    surf_color = mix(surf_color, fog_col, clamp(fog_level, 0.0, 1.0));

    tgt_color = vec4(surf_color, 1.0);
    tgt_mat = uvec4(uvec3((f_norm + 1.0) * 127.0), MAT_FIGURE);
}
