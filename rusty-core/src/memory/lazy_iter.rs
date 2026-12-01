use crate::memory::RustyValue;

/// Lazy range iterator that avoids allocating full vectors in memory.
#[derive(Debug, Clone)]
pub struct LazyRange {
    pub start: i64,
    pub end: i64,
    pub step: i64,
    pub current: i64,
}

impl LazyRange {
    pub fn new(start: i64, end: i64, step: i64) -> Self {
        let step = if step == 0 { 1 } else { step };
        Self {
            start,
            end,
            step,
            current: start,
        }
    }

    pub fn to_value(&self) -> RustyValue {
        RustyValue::LazyRange {
            start: self.start,
            end: self.end,
            step: self.step,
            current: self.current,
        }
    }

    /// Collect into a list of RustyValues (only when explicitly requested)
    pub fn collect_list(&self) -> Vec<RustyValue> {
        let mut result = Vec::new();
        let mut cur = self.start;
        if self.step > 0 {
            while cur < self.end {
                result.push(RustyValue::Int(cur));
                cur += self.step;
            }
        } else {
            while cur > self.end {
                result.push(RustyValue::Int(cur));
                cur += self.step;
            }
        }
        result
    }
}

impl Iterator for LazyRange {
    type Item = i64;

    fn next(&mut self) -> Option<Self::Item> {
        if self.step > 0 {
            if self.current < self.end {
                let val = self.current;
                self.current += self.step;
                Some(val)
            } else {
                None
            }
        } else {
            if self.current > self.end {
                let val = self.current;
                self.current += self.step;
                Some(val)
            } else {
                None
            }
        }
    }
}

