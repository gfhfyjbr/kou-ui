//! Transition + animation timing types.

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum TimeValue {
    Ms(f32),
    S(f32),
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Time(pub TimeValue);

impl Default for Time {
    fn default() -> Self {
        Self(TimeValue::Ms(0.0))
    }
}

impl Time {
    pub const fn ms(v: f32) -> Self {
        Self(TimeValue::Ms(v))
    }
    pub const fn s(v: f32) -> Self {
        Self(TimeValue::S(v))
    }

    pub fn to_ms(self) -> f32 {
        match self.0 {
            TimeValue::Ms(v) => v,
            TimeValue::S(v) => v * 1000.0,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum StepPosition {
    #[default]
    End,
    Start,
    JumpNone,
    JumpBoth,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum TimingFunction {
    #[default]
    Ease,
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    StepStart,
    StepEnd,
    Steps(u32, StepPosition),
    CubicBezier(f32, f32, f32, f32),
}

#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum TransitionProperty {
    #[default]
    All,
    None,
    Property(&'static str),
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Transition {
    pub property: TransitionProperty,
    pub duration: Time,
    pub timing_function: TimingFunction,
    pub delay: Time,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum IterationCount {
    Number(f32),
    Infinite,
}

impl Default for IterationCount {
    fn default() -> Self {
        Self::Number(1.0)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum AnimationDirection {
    #[default]
    Normal,
    Reverse,
    Alternate,
    AlternateReverse,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum AnimationFillMode {
    #[default]
    None,
    Forwards,
    Backwards,
    Both,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum AnimationPlayState {
    #[default]
    Running,
    Paused,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Animation {
    pub name: String,
    pub duration: Time,
    pub timing_function: TimingFunction,
    pub delay: Time,
    pub iteration_count: IterationCount,
    pub direction: AnimationDirection,
    pub fill_mode: AnimationFillMode,
    pub play_state: AnimationPlayState,
}

#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum WillChange {
    #[default]
    Auto,
    Properties(Vec<String>),
    ScrollPosition,
    Contents,
}
