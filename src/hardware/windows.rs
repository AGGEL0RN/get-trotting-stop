use std::io::{BufRead, BufReader};
use std::mem::size_of;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;
use crate::cpu::detection::detect_cpu;
use crate::hardware::{CoreSnapshot,CpuCapabilities,CpuInfo,CpuSnapshot,HardwareBackend,HardwareError,FrequencyLimits,MetricSource,Platform};

#[repr(C)] #[derive(Clone,Copy,Default)]
struct FileTime { low_date_time:u32, high_date_time:u32 }
impl FileTime { fn as_u64(self)->u64 {(u64::from(self.high_date_time)<<32)|u64::from(self.low_date_time)} }
#[derive(Clone,Copy)] struct SystemTimes { idle:u64,kernel:u64,user:u64 }
#[repr(C)] #[derive(Clone,Copy,Default)]
struct ProcessorPowerInformation { number:u32,max_mhz:u32,current_mhz:u32,mhz_limit:u32,max_idle_state:u32,current_idle_state:u32 }
#[repr(C)] #[derive(Clone,Copy,Default)]
struct ProcessorPerformanceInformation { idle_time:i64,kernel_time:i64,user_time:i64,dpc_time:i64,interrupt_time:i64,interrupt_count:u32 }
#[derive(Clone,Copy,Default)]
struct ProcessorTimes { idle:u64,total:u64 }
#[repr(C)] #[derive(Clone,Copy)] union PdhUnion { double_value:f64, long_value:i32, large_value:i64 }
#[repr(C)] #[derive(Clone,Copy)] struct PdhValue { status:u32,value:PdhUnion }

#[link(name="kernel32")] extern "system" {
 fn GetSystemTimes(idle:*mut FileTime,kernel:*mut FileTime,user:*mut FileTime)->i32;
 fn GetActiveProcessorCount(group:u16)->u32;
 fn QueryPerformanceCounter(value:*mut i64)->i32;
 fn QueryPerformanceFrequency(value:*mut i64)->i32;
}
#[link(name="ntdll")]
extern "system" {
 fn NtQuerySystemInformation(class:u32, information:*mut std::ffi::c_void, length:u32, return_length:*mut u32)->i32;
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Guid { data1:u32, data2:u16, data3:u16, data4:[u8;8] }

const SUB_PROCESSOR: Guid = Guid { data1:0x54533251, data2:0x82be, data3:0x4824, data4:[0x96,0xc1,0x47,0xb6,0x0b,0x74,0x0d,0x00] };
const PROCESSOR_MAX_FREQUENCY: Guid = Guid { data1:0x75b0ae3f, data2:0xbce0, data3:0x45a7, data4:[0x8c,0x89,0xc9,0x61,0x1c,0x25,0xe1,0x00] };

#[link(name="powrprof")] extern "system" {
 fn CallNtPowerInformation(level:u32,input:*const std::ffi::c_void,input_len:u32,output:*mut std::ffi::c_void,output_len:u32)->i32;
 fn PowerGetActiveScheme(root:*mut std::ffi::c_void, scheme:*mut *mut Guid)->u32;
 fn PowerReadACValueIndex(root:*mut std::ffi::c_void, scheme:*const Guid, subgroup:*const Guid, setting:*const Guid, value:*mut u32)->u32;
 fn PowerReadDCValueIndex(root:*mut std::ffi::c_void, scheme:*const Guid, subgroup:*const Guid, setting:*const Guid, value:*mut u32)->u32;
 fn PowerWriteACValueIndex(root:*mut std::ffi::c_void, scheme:*const Guid, subgroup:*const Guid, setting:*const Guid, value:u32)->u32;
 fn PowerWriteDCValueIndex(root:*mut std::ffi::c_void, scheme:*const Guid, subgroup:*const Guid, setting:*const Guid, value:u32)->u32;
 fn PowerSetActiveScheme(root:*mut std::ffi::c_void, scheme:*const Guid)->u32;
}
#[link(name="kernel32")] extern "system" { fn LocalFree(memory:*mut std::ffi::c_void)->*mut std::ffi::c_void; }
#[link(name="pdh")] extern "system" {
 fn PdhOpenQueryW(source:*const u16,user_data:usize,query:*mut *mut std::ffi::c_void)->u32;
 fn PdhAddEnglishCounterW(query:*mut std::ffi::c_void,path:*const u16,user_data:usize,counter:*mut *mut std::ffi::c_void)->u32;
 fn PdhCollectQueryData(query:*mut std::ffi::c_void)->u32;
 fn PdhGetFormattedCounterValue(counter:*mut std::ffi::c_void,format:u32,value_type:*mut u32,value:*mut PdhValue)->u32;
 fn PdhCloseQuery(query:*mut std::ffi::c_void)->u32;
}
struct PdhState { query:*mut std::ffi::c_void,counter:*mut std::ffi::c_void }
unsafe impl Send for PdhState {}
impl PdhState {
 fn new()->Self {Self{query:std::ptr::null_mut(),counter:std::ptr::null_mut()}}
 fn read_percent(&mut self)->Option<f64> {
  if self.query.is_null() {
   let path:Vec<u16>="\\Processor Information(_Total)\\% Processor Performance\0".encode_utf16().collect();
   let mut q=std::ptr::null_mut();
   if unsafe{PdhOpenQueryW(std::ptr::null(),0,&mut q)}!=0{return None}
   let mut c=std::ptr::null_mut();
   if unsafe{PdhAddEnglishCounterW(q,path.as_ptr(),0,&mut c)}!=0{unsafe{PdhCloseQuery(q)};return None}
   self.query=q;self.counter=c;
   let _=unsafe{PdhCollectQueryData(q)};
   return None;
  }
  if unsafe{PdhCollectQueryData(self.query)}!=0{return None}
  let mut kind=0u32;
  let mut value=PdhValue{status:0,value:PdhUnion{double_value:0.0}};
  if unsafe{PdhGetFormattedCounterValue(self.counter,0x200,&mut kind,&mut value)}!=0 || !matches!(value.status,0|1){return None}
  let v=unsafe{value.value.double_value};
  (v.is_finite()&&v>0.0).then_some(v)
 }
}
impl Drop for PdhState {fn drop(&mut self){if !self.query.is_null(){unsafe{PdhCloseQuery(self.query);}}}}

fn cpuid_base_frequency_mhz()->u64 {
    static BASE_MHZ: OnceLock<u64> = OnceLock::new();
    *BASE_MHZ.get_or_init(|| unsafe {
        let max_leaf = std::arch::x86_64::__cpuid(0).eax;
        if max_leaf >= 0x16 {
            let leaf = std::arch::x86_64::__cpuid(0x16);
            if leaf.eax > 0 { return u64::from(leaf.eax); }
        }
        // Older Intel CPUs (including some Haswell models) lack CPUID leaf 0x16.
        // On invariant-TSC CPUs, calibrate the reference clock against QPC once.
        let ext_max = std::arch::x86_64::__cpuid(0x8000_0000).eax;
        if ext_max < 0x8000_0007 { return 0; }
        if (std::arch::x86_64::__cpuid(0x8000_0007).edx & (1 << 8)) == 0 { return 0; }
        let mut qpc_frequency = 0_i64;
        let mut qpc_before = 0_i64;
        let mut qpc_after = 0_i64;
        if QueryPerformanceFrequency(&mut qpc_frequency) == 0 || qpc_frequency <= 0 { return 0; }
        if QueryPerformanceCounter(&mut qpc_before) == 0 { return 0; }
        let tsc_before = std::arch::x86_64::_rdtsc();
        thread::sleep(Duration::from_millis(180));
        let tsc_after = std::arch::x86_64::_rdtsc();
        if QueryPerformanceCounter(&mut qpc_after) == 0 || qpc_after <= qpc_before { return 0; }
        let elapsed_seconds = (qpc_after - qpc_before) as f64 / qpc_frequency as f64;
        let mhz = (tsc_after - tsc_before) as f64 / elapsed_seconds / 1_000_000.0;
        if mhz.is_finite() && (100.0..=10_000.0).contains(&mhz) { mhz.round() as u64 } else { 0 }
    })
}
struct SensorBridge {
    child: Child,
    receiver: Receiver<Option<f32>>,
    last_value: Option<f32>,
}

impl SensorBridge {
    fn start() -> Option<Self> {
        // The helper is embedded into the main executable by build.rs.
        // Extract it to a per-user temporary folder so the standalone EXE works.
        static BRIDGE_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/GTS-SensorBridge.exe"));
        if BRIDGE_BYTES.is_empty() {
            return None;
        }
        let directory = std::env::temp_dir().join("GetTrottingStop");
        std::fs::create_dir_all(&directory).ok()?;
        let executable = directory.join("GTS-SensorBridge.exe");
        let needs_write = std::fs::metadata(&executable).map(|m| m.len() != BRIDGE_BYTES.len() as u64).unwrap_or(true);
        if needs_write {
            std::fs::write(&executable, BRIDGE_BYTES).ok()?;
        }
        let mut child = Command::new(executable)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let stdout = child.stdout.take()?;
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let value = line.ok().and_then(|line| {
                    let raw = line.split('|').next()?.trim().parse::<f32>().ok()?;
                    (raw.is_finite() && (-10.0..=150.0).contains(&raw)).then_some(raw)
                });
                if sender.send(value).is_err() {
                    break;
                }
            }
        });
        Some(Self { child, receiver, last_value: None })
    }

    fn latest(&mut self) -> Option<f32> {
        while let Ok(value) = self.receiver.try_recv() {
            self.last_value = value;
        }
        self.last_value
    }
}

impl Drop for SensorBridge {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub struct WindowsBackend { previous_times:Mutex<Option<SystemTimes>>,previous_processor_times:Mutex<Vec<ProcessorTimes>>,pdH:Mutex<PdhState>,sensor_bridge:Mutex<Option<SensorBridge>> }
impl WindowsBackend {
 pub fn new()->Self{Self{previous_times:Mutex::new(None),previous_processor_times:Mutex::new(Vec::new()),pdH:Mutex::new(PdhState::new()),sensor_bridge:Mutex::new(SensorBridge::start())}}

 /// Reads the active Windows maximum-frequency policy in MHz.
 /// A value of zero means that Windows has no explicit frequency cap.
 fn read_max_frequency_policy() -> Result<u32,HardwareError> {
  let mut scheme: *mut Guid = std::ptr::null_mut();
  let status=unsafe { PowerGetActiveScheme(std::ptr::null_mut(),&mut scheme) };
  if status!=0 || scheme.is_null(){return Err(HardwareError::DeviceUnavailable);}
  let mut value=0u32;
  let read_status=unsafe { PowerReadACValueIndex(std::ptr::null_mut(),scheme,&SUB_PROCESSOR,&PROCESSOR_MAX_FREQUENCY,&mut value) };
  unsafe { LocalFree(scheme.cast()); }
  if read_status!=0{return Err(HardwareError::Unsupported);}
  if value!=0 && !(100..=64_000).contains(&value){
   return Err(HardwareError::ReadError(format!("Windows returned an invalid maximum CPU frequency: {value} MHz")));
  }
  Ok(value)
 }

 /// Applies a numeric MHz ceiling to both AC and DC power policy.
 /// Zero removes the explicit cap and restores OS-managed frequency selection.
 fn write_max_frequency_policy(max_mhz:u32)->Result<(),HardwareError>{
  if max_mhz!=0 && !(100..=64_000).contains(&max_mhz){
   return Err(HardwareError::WriteError("Maximum frequency must be 0 (unlimited) or between 100 and 64000 MHz".into()));
  }
  let mut scheme:*mut Guid=std::ptr::null_mut();
  let status=unsafe{PowerGetActiveScheme(std::ptr::null_mut(),&mut scheme)};
  if status!=0||scheme.is_null(){return Err(HardwareError::DeviceUnavailable);}
  let mut old_ac=0u32;let mut old_dc=0u32;
  let read_ok=unsafe{
   PowerReadACValueIndex(std::ptr::null_mut(),scheme,&SUB_PROCESSOR,&PROCESSOR_MAX_FREQUENCY,&mut old_ac)==0 &&
   PowerReadDCValueIndex(std::ptr::null_mut(),scheme,&SUB_PROCESSOR,&PROCESSOR_MAX_FREQUENCY,&mut old_dc)==0
  };
  if !read_ok{unsafe{LocalFree(scheme.cast());}return Err(HardwareError::Unsupported);}
  let write_ok=unsafe{
   PowerWriteACValueIndex(std::ptr::null_mut(),scheme,&SUB_PROCESSOR,&PROCESSOR_MAX_FREQUENCY,max_mhz)==0 &&
   PowerWriteDCValueIndex(std::ptr::null_mut(),scheme,&SUB_PROCESSOR,&PROCESSOR_MAX_FREQUENCY,max_mhz)==0
  };
  if !write_ok{
   unsafe{
    PowerWriteACValueIndex(std::ptr::null_mut(),scheme,&SUB_PROCESSOR,&PROCESSOR_MAX_FREQUENCY,old_ac);
    PowerWriteDCValueIndex(std::ptr::null_mut(),scheme,&SUB_PROCESSOR,&PROCESSOR_MAX_FREQUENCY,old_dc);
    LocalFree(scheme.cast());
   }
   return Err(HardwareError::WriteError("Windows rejected the MHz limit; previous AC/DC values were restored".into()));
  }
  let apply_status=unsafe{PowerSetActiveScheme(std::ptr::null_mut(),scheme)};
  unsafe{LocalFree(scheme.cast());}
  if apply_status!=0{return Err(HardwareError::WriteError(format!("MHz limit was written but Windows could not activate the power plan (code {apply_status})")));}
  Ok(())
 }
 fn read_system_times()->Result<SystemTimes,HardwareError>{
  let mut idle=FileTime::default();let mut kernel=FileTime::default();let mut user=FileTime::default();
  if unsafe{GetSystemTimes(&mut idle,&mut kernel,&mut user)}==0{return Err(HardwareError::DeviceUnavailable)}
  Ok(SystemTimes{idle:idle.as_u64(),kernel:kernel.as_u64(),user:user.as_u64()})
 }
 fn read_processor_info()->Option<(Vec<CoreSnapshot>,u64)>{
  let count=unsafe{GetActiveProcessorCount(0xffff)} as usize;if count==0{return None}
  let mut info=vec![ProcessorPowerInformation::default();count];
  let len=u32::try_from(size_of::<ProcessorPowerInformation>().checked_mul(count)?).ok()?;
  if unsafe{CallNtPowerInformation(11,std::ptr::null(),0,info.as_mut_ptr().cast(),len)}<0{return None}
  let max=info.iter().map(|x|u64::from(x.max_mhz)).max().unwrap_or(0);
  let cores=info.into_iter().enumerate().map(|(i,x)|CoreSnapshot{logical_id:i,package_id:None,physical_core_id:None,frequency_mhz:(x.current_mhz>0).then_some(u64::from(x.current_mhz)),load_percent:None}).collect();
  Some((cores,max))
 }
 fn read_per_processor_loads(&self)->Option<Vec<Option<f32>>> {
  let count=unsafe{GetActiveProcessorCount(0xffff)} as usize;
  if count==0{return None}
  let mut info=vec![ProcessorPerformanceInformation::default();count];
  let length=u32::try_from(size_of::<ProcessorPerformanceInformation>().checked_mul(count)?).ok()?;
  let status=unsafe{NtQuerySystemInformation(8,info.as_mut_ptr().cast(),length,std::ptr::null_mut())};
  if status<0{return None}
  let current:Vec<ProcessorTimes>=info.iter().map(|x|{
   let idle=x.idle_time.max(0) as u64;
   let total=x.kernel_time.max(0).saturating_add(x.user_time.max(0)) as u64;
   ProcessorTimes{idle,total}
  }).collect();
  let mut previous=self.previous_processor_times.lock().unwrap_or_else(|p|p.into_inner());
  let loads=if previous.len()!=current.len(){vec![None;current.len()]}else{
   current.iter().zip(previous.iter()).map(|(now,before)|{
    let total=now.total.saturating_sub(before.total);
    let idle=now.idle.saturating_sub(before.idle);
    if total==0{None}else{
     Some((total.saturating_sub(idle) as f64/total as f64*100.0).clamp(0.0,100.0) as f32)
    }
   }).collect()
  };
  *previous=current;
  Some(loads)
 }
 fn calculate_load(&self,now:SystemTimes)->Option<f32>{
  let mut prev=self.previous_times.lock().unwrap_or_else(|p|p.into_inner());
  let result=(*prev).and_then(|p|{
   let idle=now.idle.saturating_sub(p.idle);
   let total=now.kernel.saturating_add(now.user).saturating_sub(p.kernel.saturating_add(p.user));
   if total==0{return None}
   Some((total.saturating_sub(idle) as f64/total as f64*100.0).clamp(0.0,100.0) as f32)
  });*prev=Some(now);result
 }
}
impl Default for WindowsBackend{fn default()->Self{Self::new()}}
impl HardwareBackend for WindowsBackend{
 fn platform(&self)->Platform{Platform::Windows}
 fn detect_cpu(&self)->Result<CpuInfo,HardwareError>{Ok(detect_cpu())}
 fn capabilities(&self)->Result<CpuCapabilities,HardwareError>{
  let frequency_control=matches!(Self::read_max_frequency_policy(),Ok(_));
  let temperature_read = self.sensor_bridge.lock().unwrap_or_else(|p| p.into_inner())
   .as_mut().and_then(SensorBridge::latest).is_some();
  Ok(CpuCapabilities{load_read:true,frequency_read:true,per_core_frequency_read:true,frequency_control,frequency_limits_read:frequency_control,temperature_read,..CpuCapabilities::default()})
 }
 fn read_frequency_limits(&self)->Result<Option<FrequencyLimits>,HardwareError>{
  let max_mhz=Self::read_max_frequency_policy()?;
  let hardware_max_mhz=Self::read_processor_info().map(|(_,max)|max).filter(|v|*v>0).unwrap_or(64_000);
  Ok(Some(FrequencyLimits{
   unit:crate::hardware::ControlUnit::Megahertz,
   min_khz:0,
   max_khz:u64::from(max_mhz),
   hardware_min_khz:100,
   hardware_max_khz:u64::from(hardware_max_mhz.max(100)),
  }))
 }
 fn set_frequency_limits(&self,min_khz:u64,max_khz:u64)->Result<(),HardwareError>{
  if min_khz!=0{return Err(HardwareError::Unsupported);}
  let max_mhz=u32::try_from(max_khz).map_err(|_|HardwareError::WriteError("Maximum frequency is outside the supported numeric range".into()))?;
  Self::write_max_frequency_policy(max_mhz)
 }
 fn read_snapshot(&self)->Result<CpuSnapshot,HardwareError>{
  let load=self.calculate_load(Self::read_system_times()?);
  let (mut cores,_reported_max_mhz)=Self::read_processor_info().unwrap_or_default();
  if let Some(per_processor_loads)=self.read_per_processor_loads(){
   for (core,load) in cores.iter_mut().zip(per_processor_loads){core.load_percent=load;}
  }
  let base_mhz=cpuid_base_frequency_mhz();
  let percent=self.pdH.lock().unwrap_or_else(|p|p.into_inner()).read_percent();
  let effective=percent.and_then(|p|(base_mhz>0).then_some((base_mhz as f64*p/100.0).round() as u64));
  let reported=cores.iter().filter_map(|c|c.frequency_mhz).max();
  let frequency=effective.or(reported);
  let source=if effective.is_some(){Some(MetricSource::WindowsPerformanceCounter)}else if reported.is_some(){Some(MetricSource::WindowsPowerInformation)}else{None};
  let temperature = self.sensor_bridge.lock().unwrap_or_else(|p| p.into_inner())
      .as_mut().and_then(SensorBridge::latest);
  Ok(CpuSnapshot{frequency_mhz:frequency,temperature_c:temperature,temperature_source:temperature.map(|_|MetricSource::LibreHardwareMonitor),load_percent:load,cores,frequency_source:source,load_source:load.map(|_|MetricSource::WindowsSystemTimes),..CpuSnapshot::default()})
 }
}
