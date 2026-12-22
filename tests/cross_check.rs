//! 与 `lunar-rs` 的 EightChar 对拍，验证四柱计算。

use baguabazi::bazi::{ChartOptions, DayBoundary, compute_chart};
use chrono::NaiveDate;
use lunar_rs::{LunarSect1EightCharProvider, Solar};

fn lunar_pillars(y: i32, m: i32, d: i32, h: i32, sect1: bool) -> [String; 4] {
    let solar = Solar::from_ymd_hms(y, m, d, h, 0, 0).unwrap();
    let lunar = solar.lunar();
    let ec = if sect1 {
        lunar.eight_char_with_provider(&LunarSect1EightCharProvider::new())
    } else {
        lunar.get_eight_char()
    };
    [ec.year(), ec.month(), ec.day(), ec.time()]
}

fn our_pillars(y: i32, m: u32, d: u32, h: u32, opts: ChartOptions) -> [String; 4] {
    let dt = NaiveDate::from_ymd_opt(y, m, d)
        .unwrap()
        .and_hms_opt(h, 0, 0)
        .unwrap();
    let chart = compute_chart(dt, None, &opts).unwrap();
    [
        chart.pillars.year.gan_zhi.clone(),
        chart.pillars.month.gan_zhi.clone(),
        chart.pillars.day.gan_zhi.clone(),
        chart.pillars.hour.gan_zhi.clone(),
    ]
}

#[test]
fn cross_check_wide_range_of_dates() {
    let mut checked = 0usize;
    // 1950 - 2050，抽样年份、月份、日期、时辰
    for year in (1950..=2050).step_by(5) {
        for month in 1..=12u32 {
            for day in [1u32, 15, 28] {
                for hour in [0u32, 6, 12, 18, 23] {
                    // ZiChu ↔ lunar-rs sect 1；Midnight(时干次日) ↔ lunar-rs sect 2
                    let zichu = ChartOptions {
                        day_boundary: DayBoundary::ZiChu,
                        ..Default::default()
                    };
                    let ours = our_pillars(year, month, day, hour, zichu);
                    let theirs = lunar_pillars(year, month as i32, day as i32, hour as i32, true);
                    assert_eq!(
                        ours, theirs,
                        "ZiChu mismatch at {year}-{month:02}-{day:02} {hour:02}:00"
                    );

                    let midnight_next = ChartOptions {
                        day_boundary: DayBoundary::Midnight,
                        midnight_hour_from_next_day: true,
                        ..Default::default()
                    };
                    let ours2 = our_pillars(year, month, day, hour, midnight_next);
                    let theirs2 = lunar_pillars(year, month as i32, day as i32, hour as i32, false);
                    assert_eq!(
                        ours2, theirs2,
                        "Midnight mismatch at {year}-{month:02}-{day:02} {hour:02}:00"
                    );
                    checked += 2;
                }
            }
        }
    }
    assert!(checked > 7000, "should check a large sample, got {checked}");
}

#[test]
fn cross_check_around_lichun_boundaries() {
    for year in 1980..=2040 {
        // 用 lunar-rs 自己的节气时刻，在节气前后各 1 分钟都没有可表示的分钟级差异时，
        // 取当天 00:00 和 23:00 两个时刻对拍即可覆盖立春日期附近。
        let lichun = baguabazi::solar_terms::li_chun(year).unwrap();
        let date = lichun.date();
        for hour in [0u32, 23] {
            let ours = our_pillars(
                date.format("%Y").to_string().parse().unwrap(),
                date.format("%m").to_string().parse().unwrap(),
                date.format("%d").to_string().parse().unwrap(),
                hour,
                ChartOptions {
                    day_boundary: DayBoundary::ZiChu,
                    ..Default::default()
                },
            );
            let theirs = lunar_pillars(
                date.format("%Y").to_string().parse().unwrap(),
                date.format("%m").to_string().parse().unwrap(),
                date.format("%d").to_string().parse().unwrap(),
                hour as i32,
                true,
            );
            assert_eq!(ours, theirs, "lichun boundary mismatch {date} {hour}:00");
        }
    }
}
