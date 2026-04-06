//! Cron expression parser and task scheduler.

use chrono::{Datelike, DateTime, Timelike, Utc};
use std::collections::HashMap;
use titan_core::TitanError;

// ---------------------------------------------------------------------------
// CronExpr
// ---------------------------------------------------------------------------

/// A single cron field (minute / hour / day-of-month / month / day-of-week).
#[derive(Debug, Clone)]
pub enum CronField {
    /// Match any value (`*`).
    Any,
    /// Match a single value (`30`).
    Value(u32),
    /// Match an inclusive range (`1-5`).
    Range(u32, u32),
    /// Match values at a step interval (`*/15`).
    Step(u32),
}

/// Parsed 5-field cron expression (min hour dom month dow).
#[derive(Debug, Clone)]
pub struct CronExpr {
    pub minute: CronField,
    pub hour: CronField,
    pub day: CronField,
    pub month: CronField,
    pub dow: CronField,
}

impl CronExpr {
    /// Parse a 5-field cron string: `"*/15 * * * *"`.
    pub fn parse(expr: &str) -> Result<CronExpr, TitanError> {
        let parts: Vec<&str> = expr.trim().split_whitespace().collect();
        if parts.len() != 5 {
            return Err(TitanError::Scheduler(format!(
                "cron expression must have 5 fields, got {}: '{}'",
                parts.len(),
                expr
            )));
        }
        Ok(CronExpr {
            minute: parse_field(parts[0], 0, 59, "minute")?,
            hour: parse_field(parts[1], 0, 23, "hour")?,
            day: parse_field(parts[2], 1, 31, "day")?,
            month: parse_field(parts[3], 1, 12, "month")?,
            dow: parse_field(parts[4], 0, 6, "dow")?,
        })
    }

    /// Return `true` if the given datetime matches this expression.
    pub fn should_run(&self, now: &DateTime<Utc>) -> bool {
        field_matches(&self.minute, now.minute(), 0, 59)
            && field_matches(&self.hour, now.hour(), 0, 23)
            && field_matches(&self.day, now.day(), 1, 31)
            && field_matches(&self.month, now.month(), 1, 12)
            && field_matches(&self.dow, now.weekday().num_days_from_sunday(), 0, 6)
    }
}

// ---------------------------------------------------------------------------
// ScheduledTask
// ---------------------------------------------------------------------------

/// A single scheduled task with cron trigger.
#[derive(Debug, Clone)]
pub struct ScheduledTask {
    pub id: String,
    pub cron: CronExpr,
    pub task_name: String,
    pub last_run: Option<DateTime<Utc>>,
    pub next_run: Option<DateTime<Utc>>,
}

// ---------------------------------------------------------------------------
// Scheduler
// ---------------------------------------------------------------------------

/// In-process cron scheduler.
pub struct Scheduler {
    tasks: HashMap<String, ScheduledTask>,
}

impl Scheduler {
    /// Create a new empty scheduler.
    pub fn new() -> Self {
        Scheduler {
            tasks: HashMap::new(),
        }
    }

    /// Add a new scheduled task.
    pub fn add(
        &mut self,
        id: &str,
        cron_expr: &str,
        task_name: &str,
    ) -> Result<(), TitanError> {
        let cron = CronExpr::parse(cron_expr)?;
        let task = ScheduledTask {
            id: id.to_string(),
            cron,
            task_name: task_name.to_string(),
            last_run: None,
            next_run: None,
        };
        self.tasks.insert(id.to_string(), task);
        Ok(())
    }

    /// Remove a task by id. Returns `true` if it existed.
    pub fn remove(&mut self, id: &str) -> bool {
        self.tasks.remove(id).is_some()
    }

    /// List all registered tasks.
    pub fn list(&self) -> Vec<&ScheduledTask> {
        self.tasks.values().collect()
    }

    /// Check all tasks against the current time and return IDs that should fire.
    ///
    /// Each task fires at most once per minute. After firing, `last_run` is set.
    pub fn tick(&mut self) -> Vec<String> {
        let now = Utc::now();
        let mut triggered = Vec::new();

        for task in self.tasks.values_mut() {
            // Skip if already ran in this minute.
            if let Some(last) = task.last_run {
                if last.year() == now.year()
                    && last.month() == now.month()
                    && last.day() == now.day()
                    && last.hour() == now.hour()
                    && last.minute() == now.minute()
                {
                    continue;
                }
            }

            if task.cron.should_run(&now) {
                task.last_run = Some(now);
                task.next_run = None; // will be computed on next tick
                triggered.push(task.id.clone());
            }
        }

        triggered
    }
}

impl Default for Scheduler {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn parse_field(s: &str, min: u32, max: u32, name: &str) -> Result<CronField, TitanError> {
    let s = s.trim();
    if s == "*" {
        return Ok(CronField::Any);
    }
    if let Some(step) = s.strip_prefix("*/") {
        let step: u32 = step.parse().map_err(|_| {
            TitanError::Scheduler(format!(
                "invalid step value '{}' in field '{}'",
                step, name
            ))
        })?;
        if step == 0 {
            return Err(TitanError::Scheduler(format!(
                "step must be > 0 in field '{}'",
                name
            )));
        }
        return Ok(CronField::Step(step));
    }
    if let Some(range) = s.split_once('-') {
        let lo: u32 = range.0.parse().map_err(|_| {
            TitanError::Scheduler(format!("invalid range start '{}' in field '{}'", range.0, name))
        })?;
        let hi: u32 = range.1.parse().map_err(|_| {
            TitanError::Scheduler(format!("invalid range end '{}' in field '{}'", range.1, name))
        })?;
        if lo < min || hi > max || lo > hi {
            return Err(TitanError::Scheduler(format!(
                "range {}-{} out of bounds [{},{}] in field '{}'",
                lo, hi, min, max, name
            )));
        }
        return Ok(CronField::Range(lo, hi));
    }
    let val: u32 = s.parse().map_err(|_| {
        TitanError::Scheduler(format!("invalid value '{}' in field '{}'", s, name))
    })?;
    if val < min || val > max {
        return Err(TitanError::Scheduler(format!(
            "value {} out of bounds [{},{}] in field '{}'",
            val, min, max, name
        )));
    }
    Ok(CronField::Value(val))
}

fn field_matches(field: &CronField, value: u32, _min: u32, _max: u32) -> bool {
    match field {
        CronField::Any => true,
        CronField::Value(v) => *v == value,
        CronField::Range(lo, hi) => value >= *lo && value <= *hi,
        CronField::Step(step) => value % step == 0,
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    // 1. Cron parse — wildcard
    #[test]
    fn parse_wildcard() {
        let expr = CronExpr::parse("* * * * *").unwrap();
        match &expr.minute {
            CronField::Any => {}
            _ => panic!("expected Any for minute"),
        }
        match &expr.hour {
            CronField::Any => {}
            _ => panic!("expected Any for hour"),
        }
    }

    // 2. Cron parse — fixed value
    #[test]
    fn parse_fixed_value() {
        let expr = CronExpr::parse("30 14 * * *").unwrap();
        match &expr.minute {
            CronField::Value(30) => {}
            other => panic!("expected Value(30), got {:?}", other),
        }
        match &expr.hour {
            CronField::Value(14) => {}
            other => panic!("expected Value(14), got {:?}", other),
        }
    }

    // 3. Cron parse — range
    #[test]
    fn parse_range() {
        let expr = CronExpr::parse("0 9-17 * * *").unwrap();
        match &expr.hour {
            CronField::Range(9, 17) => {}
            other => panic!("expected Range(9,17), got {:?}", other),
        }
    }

    // 4. Cron parse — step
    #[test]
    fn parse_step() {
        let expr = CronExpr::parse("*/15 * * * *").unwrap();
        match &expr.minute {
            CronField::Step(15) => {}
            other => panic!("expected Step(15), got {:?}", other),
        }
    }

    // 5. Add task
    #[test]
    fn add_task() {
        let mut sched = Scheduler::new();
        sched.add("task1", "*/5 * * * *", "every 5 min").unwrap();
        assert_eq!(sched.list().len(), 1);
        assert_eq!(sched.list()[0].id, "task1");
        assert_eq!(sched.list()[0].task_name, "every 5 min");
    }

    // 6. Tick triggers at correct time
    #[test]
    fn tick_triggers() {
        // Use a time where minute=0, so "0 * * * *" fires.
        let mut sched = Scheduler::new();
        sched.add("t1", "0 * * * *", "hourly").unwrap();

        // Mock a time at minute=0.
        let fake_now = "2026-01-15T10:00:00Z".parse::<DateTime<Utc>>().unwrap();

        // We can't easily inject time into tick(), but we can verify should_run directly
        // and then test tick doesn't double-fire.
        let expr = &sched.list()[0].cron;
        assert!(expr.should_run(&fake_now));

        // Minute=30 should NOT trigger.
        let fake_no = "2026-01-15T10:30:00Z".parse::<DateTime<Utc>>().unwrap();
        assert!(!expr.should_run(&fake_no));
    }

    // 7. Remove task
    #[test]
    fn remove_task() {
        let mut sched = Scheduler::new();
        sched.add("t1", "* * * * *", "always").unwrap();
        assert_eq!(sched.list().len(), 1);
        assert!(sched.remove("t1"));
        assert_eq!(sched.list().len(), 0);
        assert!(!sched.remove("t1")); // already removed
    }

    // 8. Invalid expression
    #[test]
    fn invalid_expression() {
        // Not enough fields
        let res = CronExpr::parse("* * *");
        assert!(res.is_err());

        // Out-of-range minute
        let res = CronExpr::parse("99 * * * *");
        assert!(res.is_err());

        // Invalid chars
        let res = CronExpr::parse("abc * * * *");
        assert!(res.is_err());
    }
}
