use laminate_core::{
    error::EdaError,
    verification::{RuleId, Severity, VerificationContext, VerificationRule, Violation},
};

/// Flags components whose solved junction temperature exceeds a limit.
#[derive(Debug, Clone, PartialEq)]
pub struct ThermalLimitRule {
    pub max_temperature_c: f64,
}

impl Default for ThermalLimitRule {
    fn default() -> Self {
        Self {
            max_temperature_c: 85.0,
        }
    }
}

impl VerificationRule for ThermalLimitRule {
    fn id(&self) -> RuleId {
        RuleId("thermal.limit".into())
    }

    fn check(&self, context: &VerificationContext) -> Vec<Violation> {
        let Some(thermal) = &context.thermal else {
            return Vec::new();
        };
        thermal
            .profile
            .samples
            .iter()
            .filter(|sample| sample.temperature_c > self.max_temperature_c)
            .map(|sample| Violation {
                rule: self.id(),
                severity: Severity::Error,
                subject: sample.reference.clone(),
                message: format!(
                    "temperature {:.1}C exceeds limit {:.1}C",
                    sample.temperature_c, self.max_temperature_c
                ),
            })
            .collect()
    }
}

/// Flags closely placed component pairs with a large temperature difference.
#[derive(Debug, Clone, PartialEq)]
pub struct ThermalCouplingRule {
    pub neighbor_distance_mm: f64,
    pub max_delta_c: f64,
}

impl Default for ThermalCouplingRule {
    fn default() -> Self {
        Self {
            neighbor_distance_mm: 15.0,
            max_delta_c: 30.0,
        }
    }
}

impl VerificationRule for ThermalCouplingRule {
    fn id(&self) -> RuleId {
        RuleId("thermal.coupling".into())
    }

    fn check(&self, context: &VerificationContext) -> Vec<Violation> {
        let Some(thermal) = &context.thermal else {
            return Vec::new();
        };
        if self.neighbor_distance_mm <= 0.0 || self.max_delta_c < 0.0 {
            return Vec::new();
        }
        let mut violations = Vec::new();
        for sample in &thermal.profile.samples {
            for neighbor in &thermal.profile.samples {
                if sample.reference >= neighbor.reference {
                    continue;
                }
                let dx = sample.x - neighbor.x;
                let dy = sample.y - neighbor.y;
                let distance = (dx * dx + dy * dy).sqrt();
                if distance > self.neighbor_distance_mm {
                    continue;
                }
                let delta = (sample.temperature_c - neighbor.temperature_c).abs();
                if delta > self.max_delta_c {
                    violations.push(Violation {
                        rule: self.id(),
                        severity: Severity::Warning,
                        subject: format!("{}:{}", sample.reference, neighbor.reference),
                        message: format!(
                            "temperature delta {delta:.1}C exceeds {:.1}C at {distance:.1}mm",
                            self.max_delta_c
                        ),
                    });
                }
            }
        }
        violations
    }
}

pub fn default_rules() -> Vec<Box<dyn VerificationRule>> {
    vec![
        Box::new(ThermalLimitRule::default()),
        Box::new(ThermalCouplingRule::default()),
    ]
}

pub fn validate_rules(rules: &[Box<dyn VerificationRule>]) -> Result<(), EdaError> {
    if rules.is_empty() {
        return Err(EdaError::InvalidParameter("no verification rules".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use laminate_core::{
        analysis::{ThermalInput, ThermalNode, ThermalProfile, ThermalSample},
        verification::{verify, ThermalContext},
    };

    fn context(hot: f64, cool: f64) -> VerificationContext {
        let nodes = vec![
            ThermalNode {
                reference: "U1".into(),
                x: 0.0,
                y: 0.0,
                power_w: 1.0,
            },
            ThermalNode {
                reference: "R1".into(),
                x: 5.0,
                y: 0.0,
                power_w: 0.1,
            },
        ];
        let input = ThermalInput {
            schema_version: "0.1.0".into(),
            source: "test".into(),
            input_hash: 1,
            ambient_c: 25.0,
            nodes,
            warnings: Vec::new(),
        };
        let profile = ThermalProfile {
            schema_version: "0.1.0".into(),
            source: "test".into(),
            input_hash: 1,
            ambient_c: 25.0,
            samples: vec![
                ThermalSample {
                    reference: "U1".into(),
                    x: 0.0,
                    y: 0.0,
                    temperature_c: hot,
                },
                ThermalSample {
                    reference: "R1".into(),
                    x: 5.0,
                    y: 0.0,
                    temperature_c: cool,
                },
            ],
            warnings: Vec::new(),
        };
        VerificationContext {
            thermal: Some(ThermalContext { input, profile }),
        }
    }

    #[test]
    fn thermal_limit_flags_overheating() {
        let rule = ThermalLimitRule {
            max_temperature_c: 80.0,
        };
        let violations = rule.check(&context(95.0, 40.0));
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].subject, "U1");
        assert_eq!(violations[0].severity, Severity::Error);
    }

    #[test]
    fn coupling_flags_close_hot_pair() {
        let rule = ThermalCouplingRule::default();
        let violations = rule.check(&context(95.0, 40.0));
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].severity, Severity::Warning);
        assert!(violations[0].subject.contains("R1"));
    }

    #[test]
    fn report_integrates_rules() {
        let rules: Vec<Box<dyn VerificationRule>> = vec![
            Box::new(ThermalLimitRule {
                max_temperature_c: 80.0,
            }),
            Box::new(ThermalCouplingRule::default()),
        ];
        let refs: Vec<&dyn VerificationRule> = rules.iter().map(|r| r.as_ref()).collect();
        let report = verify(&context(95.0, 40.0), &refs);
        assert!(!report.passed);
        assert_eq!(report.violations.len(), 2);
    }
}
