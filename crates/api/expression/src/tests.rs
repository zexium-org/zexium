use super::*;

#[test]
fn test_expression_parser_and_evaluation() {
    let expr = CompiledExpression::parse("time * 10 + 5").unwrap();
    let ctx = ExpressionEvalContext {
        object_id: 1,
        frame: 30,
        time_seconds: 2.5,
        current_value: 0.0,
    };
    let val = expr.evaluate(&ctx, None);
    assert!((val - 30.0).abs() < 1e-5); // 2.5 * 10 + 5 = 30.0

    let expr2 = CompiledExpression::parse("sin(time) * 100").unwrap();
    let val2 = expr2.evaluate(&ctx, None);
    assert!(2.5f32.sin().mul_add(-100.0, val2).abs() < 1e-5);

    let expr3 = CompiledExpression::parse("clamp(value + 10, 0, 50)").unwrap();
    let ctx3 = ExpressionEvalContext {
        object_id: 1,
        frame: 0,
        time_seconds: 0.0,
        current_value: 45.0,
    };
    let val3 = expr3.evaluate(&ctx3, None);
    assert_eq!(val3, 50.0); // 45 + 10 = 55 -> clamped to 50
}

#[test]
fn test_vtable_and_host_binding() {
    static DUMMY_HOST: ExpressionHostVTable = ExpressionHostVTable {
        get_property: dummy_get_property,
        get_time_seconds: dummy_get_time,
        get_frame: dummy_get_frame,
        get_fps: dummy_get_fps,
        get_object_layer: dummy_get_layer,
    };

    unsafe extern "C" fn dummy_get_property(
        _obj_id: usize,
        prop_name: StrRef,
        _fallback: f32,
    ) -> f32 {
        let name = unsafe { prop_name.as_str() };
        if name == "X" { 123.4 } else { 0.0 }
    }

    unsafe extern "C" fn dummy_get_time() -> f64 {
        3.0
    }
    unsafe extern "C" fn dummy_get_frame() -> i32 {
        90
    }
    unsafe extern "C" fn dummy_get_fps() -> f32 {
        30.0
    }
    unsafe extern "C" fn dummy_get_layer(_obj_id: usize) -> i32 {
        0
    }

    bind_expression_host(&STANDARD_EXPRESSION_ENGINE_VTABLE, &DUMMY_HOST);

    let script = StrRef::from_str("prop('X') * 2 + time");
    let handle = unsafe { (STANDARD_EXPRESSION_ENGINE_VTABLE.compile)(script) };
    assert_ne!(handle, 0);

    let ctx = ExpressionEvalContext {
        object_id: 42,
        frame: 90,
        time_seconds: 3.0,
        current_value: 0.0,
    };

    let res = unsafe { (STANDARD_EXPRESSION_ENGINE_VTABLE.evaluate)(handle, &raw const ctx) };
    // 123.4 * 2 + 3.0 = 246.8 + 3.0 = 249.8
    assert!((res - 249.8).abs() < 1e-4);

    unsafe {
        (STANDARD_EXPRESSION_ENGINE_VTABLE.release)(handle);
    }
}
