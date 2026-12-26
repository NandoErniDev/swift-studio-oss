fn main() {
    for (pid, frame, layer) in swiftstudio::preview::list_windows() {
        println!("pid={pid} layer={layer} x={:.0} y={:.0} w={:.0} h={:.0}", frame.0, frame.1, frame.2, frame.3);
    }
}
