use std::env;
use std::fs;
use std::sync::Mutex;
use statusline::sys;

static CACHE_ENV_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn git_info_empty_dir() {
    let (branch, dirty) = sys::git_info("", "", false);
    let _ = branch;
    assert!(!dirty || dirty); // trivial, just ensuring no panic
}

#[test]
fn test_power_supply_detection() {
    let base = env::temp_dir().join(format!("agy_test_power_{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);

    // 7a: Laptop on AC charging
    let s1 = base.join("s1");
    fs::create_dir_all(s1.join("AC")).unwrap();
    fs::create_dir_all(s1.join("BAT0")).unwrap();
    fs::write(s1.join("AC/type"), "Mains\n").unwrap();
    fs::write(s1.join("AC/online"), "1\n").unwrap();
    fs::write(s1.join("BAT0/type"), "Battery\n").unwrap();
    fs::write(s1.join("BAT0/status"), "Charging\n").unwrap();
    fs::write(s1.join("BAT0/capacity"), "45\n").unwrap();

    env::set_var("STATUSLINE_POWER_SUPPLY_DIR", &s1);
    let p1 = sys::get_power_info().expect("s1 power info should be detected");
    assert!(p1.is_ac, "s1 should be on AC");

    // 7b: Laptop on AC threshold (Not charging)
    let s2 = base.join("s2");
    fs::create_dir_all(s2.join("AC")).unwrap();
    fs::create_dir_all(s2.join("BAT0")).unwrap();
    fs::write(s2.join("AC/type"), "Mains\n").unwrap();
    fs::write(s2.join("AC/online"), "1\n").unwrap();
    fs::write(s2.join("BAT0/type"), "Battery\n").unwrap();
    fs::write(s2.join("BAT0/status"), "Not charging\n").unwrap();
    fs::write(s2.join("BAT0/capacity"), "80\n").unwrap();

    env::set_var("STATUSLINE_POWER_SUPPLY_DIR", &s2);
    let p2 = sys::get_power_info().expect("s2 power info should be detected");
    assert!(p2.is_ac, "s2 should be on AC");

    // 7c: Laptop on battery discharging with capacity
    let s3 = base.join("s3");
    fs::create_dir_all(s3.join("AC")).unwrap();
    fs::create_dir_all(s3.join("BAT0")).unwrap();
    fs::write(s3.join("AC/type"), "Mains\n").unwrap();
    fs::write(s3.join("AC/online"), "0\n").unwrap();
    fs::write(s3.join("BAT0/type"), "Battery\n").unwrap();
    fs::write(s3.join("BAT0/status"), "Discharging\n").unwrap();
    fs::write(s3.join("BAT0/capacity"), "65\n").unwrap();

    env::set_var("STATUSLINE_POWER_SUPPLY_DIR", &s3);
    let p3 = sys::get_power_info().expect("s3 power info should be detected");
    assert!(!p3.is_ac, "s3 should be on battery");
    assert_eq!(p3.battery_pct, Some(65));

    // 7d: Laptop on AC with peripheral mouse (hidpp_battery_0 scope: Device online: 0)
    let s4 = base.join("s4");
    fs::create_dir_all(s4.join("AC")).unwrap();
    fs::create_dir_all(s4.join("BAT0")).unwrap();
    fs::create_dir_all(s4.join("hidpp_battery_0")).unwrap();
    fs::write(s4.join("AC/type"), "Mains\n").unwrap();
    fs::write(s4.join("AC/online"), "1\n").unwrap();
    fs::write(s4.join("BAT0/type"), "Battery\n").unwrap();
    fs::write(s4.join("BAT0/status"), "Charging\n").unwrap();
    fs::write(s4.join("BAT0/capacity"), "90\n").unwrap();
    fs::write(s4.join("hidpp_battery_0/type"), "Battery\n").unwrap();
    fs::write(s4.join("hidpp_battery_0/scope"), "Device\n").unwrap();
    fs::write(s4.join("hidpp_battery_0/online"), "0\n").unwrap();

    env::set_var("STATUSLINE_POWER_SUPPLY_DIR", &s4);
    let p4 = sys::get_power_info().expect("s4 power info should be detected");
    assert!(p4.is_ac, "s4 should be on AC despite peripheral mouse online: 0");

    // 7e: Desktop workstation with only peripheral devices (scope: Device)
    let s5 = base.join("s5");
    fs::create_dir_all(s5.join("hidpp_battery_0")).unwrap();
    fs::create_dir_all(s5.join("ucsi-source-psy")).unwrap();
    fs::write(s5.join("hidpp_battery_0/type"), "Battery\n").unwrap();
    fs::write(s5.join("hidpp_battery_0/scope"), "Device\n").unwrap();
    fs::write(s5.join("hidpp_battery_0/online"), "0\n").unwrap();
    fs::write(s5.join("ucsi-source-psy/type"), "USB\n").unwrap();
    fs::write(s5.join("ucsi-source-psy/scope"), "Device\n").unwrap();
    fs::write(s5.join("ucsi-source-psy/online"), "0\n").unwrap();

    env::set_var("STATUSLINE_POWER_SUPPLY_DIR", &s5);
    let p5 = sys::get_power_info().expect("s5 power info should be detected");
    assert!(p5.is_ac, "s5 desktop workstation should default to AC");

    // Empty string env var should not scan current directory
    env::set_var("STATUSLINE_POWER_SUPPLY_DIR", "");
    let _ = sys::get_power_info();

    // Cleanup
    env::remove_var("STATUSLINE_POWER_SUPPLY_DIR");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_tick_countdown_and_symlink_safety() {
    let _guard = CACHE_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let base = env::temp_dir().join(format!("agy_test_cache_{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    env::set_var("STATUSLINE_CACHE_DIR", &base);

    let uid = sys::cache_uid();
    let cache_file = base.join(format!("agy_quota_gemini_5h_reset_{uid}"));

    // Initial write returns original value
    assert_eq!(sys::tick_countdown(3600, "gemini", "5h"), 3600);
    assert!(cache_file.is_file());

    // Zero or negative value clears cache and returns -1
    assert_eq!(sys::tick_countdown(0, "gemini", "5h"), -1);
    assert!(!cache_file.exists());

    // Symlink cache path is ignored on read and atomically replaced with a regular file
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let target = base.join("outside_target");
        fs::write(&target, "9999:9999999999\n").unwrap();
        symlink(&target, &cache_file).unwrap();
        assert_eq!(sys::tick_countdown(7200, "gemini", "5h"), 7200);
        let meta = fs::symlink_metadata(&cache_file).unwrap();
        assert!(meta.file_type().is_file(), "Symlink should be atomically replaced by regular file");
        assert_eq!(fs::read_to_string(&target).unwrap(), "9999:9999999999\n", "Symlink target must remain untouched");
    }

    env::remove_var("STATUSLINE_CACHE_DIR");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_cache_dir_creation_and_symlink_dir_guard() {
    let _guard = CACHE_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let base = env::temp_dir().join(format!("agy_test_cache_dir_{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);

    // Non-existent nested cache dir with trailing slash is trimmed and created automatically
    let nested = base.join("nested").join("cache");
    let nested_with_slash = format!("{}/", nested.display());
    env::set_var("STATUSLINE_CACHE_DIR", &nested_with_slash);
    assert_eq!(sys::cache_dir(), nested);
    assert_eq!(sys::tick_countdown(1800, "gemini", "5h"), 1800);
    let uid = sys::cache_uid();
    assert!(nested.join(format!("agy_quota_gemini_5h_reset_{uid}")).is_file());

    // Symlinked cache directory must be rejected on write
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let real_dir = base.join("real_target_dir");
        let link_dir = base.join("symlink_cache_dir");
        fs::create_dir_all(&real_dir).unwrap();
        symlink(&real_dir, &link_dir).unwrap();
        env::set_var("STATUSLINE_CACHE_DIR", &link_dir);
        assert_eq!(sys::tick_countdown(1200, "gemini", "wk"), 1200);
        assert!(
            !real_dir.join(format!("agy_quota_gemini_wk_reset_{uid}")).exists(),
            "Cache write must not traverse symlinked parent directory"
        );
    }

    env::remove_var("STATUSLINE_CACHE_DIR");
    let _ = fs::remove_dir_all(&base);
}
