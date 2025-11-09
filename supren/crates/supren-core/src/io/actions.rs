#[derive(Copy, Clone, PartialEq, Debug)]
pub enum ButtonAction {
    None,
    Pressed,
    Released,
    Tapped,
    DoubleTapped,
    Held,
    HeldRepeating,
}

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum TrimButtonAction {
    None,
    Pressed,
    Released,
    Held,
    HeldRepeating,
}

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum EncoderAction {
    ClockwiseBetween,
    CounterClockwiseBetween,
    ClockwiseDetent,
    CounterClockwiseDetent,
    None,
}

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum TwoPosSwitchPosition {
    High,
    Low,
}

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum ThreePosSwitchPosition {
    High,
    Middle,
    Low,
}
