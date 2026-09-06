#[tokio::main]
async fn main() {
    let instance = wgpu::Instance::default();
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions::default())
        .await
        .expect("No adapter");
    let (device, _) = adapter
        .request_device(&wgpu::DeviceDescriptor::default(), None)
        .await
        .expect("No device");

    let source = include_str!("../rendering/procedural.wgsl");
    println!("Compiling WGSL...");
    let _module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Test"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    println!("Compilation successful!");
}
