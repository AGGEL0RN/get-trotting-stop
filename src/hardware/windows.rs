use std::mem::size_of;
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
const PROCESSOR_MINIMUM: Guid = Guid { data1:0x893dee8e, data2:0x2bef, data3:0x41e0, data4:[0x89,0xc6,0xb5,0x5d,0x09,0x29,0x96,0x4c] };
const PROCESSOR_MAXIMUM: Guid = Guid { data1:0xbc5038f7, data2:0x23e0, data3:0x4960, data4:[0x96,0xda,0x33,0xab,0xaf,0x59,0x35,0xec] };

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
pub struct WindowsBackend { previous_times:Mutex<Option<SystemTimes>>,previous_processor_times:Mutex<Vec<ProcessorTimes>>,pdH:Mutex<PdhState> }
impl WindowsBackend {
 pub fn new()->Self{Self{previous_times:Mutex::new(None),previous_processor_times:Mutex::new(Vec::new()),pdH:Mutex::new(PdhState::new())}}

 /// Reads the active Windows power-plan processor state policy. These values
 /// are percentages, not MHz and not a promise of a fixed clock frequency.
 fn read_power_policy() -> Result<(u32,u32),HardwareError> {
  let mut scheme: *mut Guid = std::ptr::null_mut();
  let status = unsafe { PowerGetActiveScheme(std::ptr::null_mut(), &mut scheme) };
  if status != 0 || scheme.is_null() { return Err(HardwareError::DeviceUnavailable); }
  let mut min_value=0u32; let mut max_value=0u32;
  let min_status=unsafe { PowerReadACValueIndex(std::ptr::null_mut(),scheme,&SUB_PROCESSOR,&PROCESSOR_MINIMUM,&mut min_value) };
  let max_status=unsafe { PowerReadACValueIndex(std::ptr::null_mut(),scheme,&SUB_PROCESSOR,&PROCESSOR_MAXIMUM,&mut max_value) };
  unsafe { LocalFree(scheme.cast()); }
  if min_status != 0 || max_status != 0 { return Err(HardwareError::Unsupported); }
  if min_value > 100 || max_value > 100 || min_value > max_value {
   return Err(HardwareError::ReadError("Windows returned invalid processor power-plan values".into()));
  }
  Ok((min_value,max_value))
 }

 /// Applies min/max processor-state percentages to both AC and DC settings
 /// in the currently active power plan, then activates the plan to apply them.
 fn write_power_policy(min_value:u32,max_value:u32) -> Result<(),HardwareError> {
  if min_value > max_value || max_value > 100 {
   return Err(HardwareError::WriteError("Processor state must be between 0 and 100 percent, with minimum not exceeding maximum".into()));
  }
  let mut scheme: *mut Guid = std::ptr::null_mut();
  let status=unsafe { PowerGetActiveScheme(std::ptr::null_mut(),&mut scheme) };
  if status != 0 || scheme.is_null() { return Err(HardwareError::DeviceUnavailable); }
  let mut old_min_ac=0u32; let mut old_max_ac=0u32; let mut old_min_dc=0u32; let mut old_max_dc=0u32;
  let read_ok = unsafe {
   PowerReadACValueIndex(std::ptr::null_mut(),scheme,&SUB_PROCESSOR,&PROCESSOR_MINIMUM,&mut old_min_ac)==0 &&
   PowerReadACValueIndex(std::ptr::null_mut(),scheme,&SUB_PROCESSOR,&PROCESSOR_MAXIMUM,&mut old_max_ac)==0 &&
   PowerReadDCValueIndex(std::ptr::null_mut(),scheme,&SUB_PROCESSOR,&PROCESSOR_MINIMUM,&mut old_min_dc)==0 &&
   PowerReadDCValueIndex(std::ptr::null_mut(),scheme,&SUB_PROCESSOR,&PROCESSOR_MAXIMUM,&mut old_max_dc)==0
  };
  if !read_ok { unsafe { LocalFree(scheme.cast()); } return Err(HardwareError::Unsupported); }
  let write_ok = unsafe {
   PowerWriteACValueIndex(std::ptr::null_mut(),scheme,&SUB_PROCESSOR,&PROCESSOR_MINIMUM,min_value)==0 &&
   PowerWriteACValueIndex(std::ptr::null_mut(),scheme,&SUB_PROCESSOR,&PROCESSOR_MAXIMUM,max_value)==0 &&
   PowerWriteDCValueIndex(std::ptr::null_mut(),scheme,&SUB_PROCESSOR,&PROCESSOR_MINIMUM,min_value)==0 &&
   PowerWriteDCValueIndex(std::ptr::null_mut(),scheme,&SUB_PROCESSOR,&PROCESSOR_MAXIMUM,max_value)==0
  };
  if !write_ok {
   unsafe {
    PowerWriteACValueIndex(std::ptr::null_mut(),scheme,&SUB_PROCESSOR,&PROCESSOR_MINIMUM,old_min_ac);
    PowerWriteACValueIndex(std::ptr::null_mut(),scheme,&SUB_PROCESSOR,&PROCESSOR_MAXIMUM,old_max_ac);
    PowerWriteDCValueIndex(std::ptr::null_mut(),scheme,&SUB_PROCESSOR,&PROCESSOR_MINIMUM,old_min_dc);
    PowerWriteDCValueIndex(std::ptr::null_mut(),scheme,&SUB_PROCESSOR,&PROCESSOR_MAXIMUM,old_max_dc);
    LocalFree(scheme.cast());
   }
   return Err(HardwareError::WriteError("Windows rejected one or more power-plan settings; previous values were restored".into()));
  }
  let apply_status=unsafe { PowerSetActiveScheme(std::ptr::null_mut(),scheme) };
  unsafe { LocalFree(scheme.cast()); }
  if apply_status != 0 { return Err(HardwareError::WriteError(format!("Settings were written but Windows could not activate the power plan (code {apply_status})"))); }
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
 fn capabilities(&self)->Result<CpuCapabilities,HardwareError>{Ok(CpuCapabilities{load_read:true,frequency_read:true,per_core_frequency_read:true,performance_state_control:Self::read_power_policy().is_ok(),..CpuCapabilities::default()})}
 fn read_frequency_limits(&self)->Result<Option<FrequencyLimits>,HardwareError>{
  let (min_value,max_value)=Self::read_power_policy()?;
  Ok(Some(FrequencyLimits {
   unit: crate::hardware::ControlUnit::Percent,
   min_khz:u64::from(min_value), max_khz:u64::from(max_value),
   hardware_min_khz:0, hardware_max_khz:100,
  }))
 }
 fn set_frequency_limits(&self,min_khz:u64,max_khz:u64)->Result<(),HardwareError>{
  if min_khz>100 || max_khz>100 || min_khz>max_khz {
   return Err(HardwareError::WriteError("Windows processor state values must be in the 0–100% range".into()));
  }
  Self::write_power_policy(min_khz as u32,max_khz as u32)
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
  Ok(CpuSnapshot{frequency_mhz:frequency,load_percent:load,cores,frequency_source:source,load_source:load.map(|_|MetricSource::WindowsSystemTimes),..CpuSnapshot::default()})
 }
}
