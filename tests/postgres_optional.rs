//! 可选 PostgreSQL 后端集成测试：仅当设置 BAGUABAZI_TEST_POSTGRES_DSN 时运行。

use baguabazi::db;
use serde_json::json;

#[test]
fn postgres_backend_roundtrip_when_configured() {
    let Ok(dsn) = std::env::var("BAGUABAZI_TEST_POSTGRES_DSN") else {
        return;
    };
    let mut store = db::connect_postgres(&dsn).unwrap();
    db::init_schema(&mut store).unwrap();
    assert_eq!(db::seed_embedded(&mut store).unwrap(), 124);
    assert_eq!(db::count_rules(&mut store).unwrap(), 124);
    assert_eq!(db::load_rules(&mut store, Some("格局")).unwrap().len(), 30);
    assert_eq!(db::seed_embedded_places(&mut store).unwrap(), (34, 388));
    let beijing = db::find_city(&mut store, "北京市", "北京市")
        .unwrap()
        .expect("PostgreSQL 中应能查到北京市");
    assert!((beijing.longitude - 116.4).abs() < 0.2);

    let chart = json!({"pillars": "pg-test"});
    let id = db::save_chart_record(
        &mut store,
        "2000-01-01 00:00",
        Some("男"),
        "子初换日(23:00)",
        &chart,
    )
    .unwrap();
    let records = db::list_chart_records(&mut store, 5).unwrap();
    assert!(records.iter().any(|record| record.id == id));
    assert!(db::delete_chart_record(&mut store, id).unwrap());
}
