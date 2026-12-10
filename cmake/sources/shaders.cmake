# 明示ソースリスト（GLOB 禁止）。追加・削除はこのファイルで行う。整合は zexium_verify_sources が検査する。

set(ZEXIUM_SHADERS_EFFECTS
    ui/qml/effects/blend_layer.frag
    ui/qml/effects/borderblur.frag
    ui/qml/effects/chromatic_aberration.frag
    ui/qml/effects/clip_by_upper_object.frag
    ui/qml/effects/clipping.frag
    ui/qml/effects/colorcorrection.frag
    ui/qml/effects/diagonal_clipping.frag
    ui/qml/effects/diffuse_light.frag
    ui/qml/effects/directionalblur.frag
    ui/qml/effects/drop_shadow.frag
    ui/qml/effects/image_loop.frag
    ui/qml/effects/lensblur.frag
    ui/qml/effects/mask.frag
    ui/qml/effects/mosaic.frag
    ui/qml/effects/motionblur.frag
    ui/qml/effects/pixelsorter.comp
    ui/qml/effects/radialblur.frag
    ui/qml/effects/transform.frag
    ui/qml/effects/vibration.frag
)

set(ZEXIUM_SHADERS_OBJECTS
)

set(ZEXIUM_SHADERS_COMMON
    ui/qml/common/shaders/blit.frag
    ui/qml/common/shaders/blit.vert
    ui/qml/common/shaders/composite_layer.frag
    ui/qml/common/shaders/composite_output.frag
    ui/qml/common/shaders/composite_quad.vert
    ui/qml/common/shaders/input_to_linear.comp
)
