//! Bounded, task-owned GUI-22 DPMI memory and LDT services.
//! This is private to the one-shot protected DOS specimen and is not a kernel ABI.
use super::{exceptions, r10, r11};
use crate::{arch::x86_64::memory, frames::{Lease, PAGE_SIZE}};
use super::r10::le32::{IMAGE_BASE, Plan};

const MAX_BLOCKS: usize = 4;
const MAX_BLOCK_PAGES: usize = 16;
const MAX_TOTAL_PAGES: usize = 32;
const MAX_DESCRIPTORS: usize = 15;
const OWNER: u8 = 1;
const ERR_INVALID_SELECTOR: u16 = 0x8022;
const ERR_INVALID_VALUE: u16 = 0x8021;
const ERR_NO_MEMORY: u16 = 0x8012;

#[repr(C)]
struct Frame {
    r15:u64, r14:u64, r13:u64, r12:u64, r11:u64, r10:u64, r9:u64, r8:u64,
    rdi:u64, rsi:u64, rbp:u64, rdx:u64, rcx:u64, rbx:u64, rax:u64,
    vector:u64, error:u64, rip:u64, cs:u64, rflags:u64, rsp:u64, ss:u64,
}
const FRAME: usize = core::mem::size_of::<Frame>() / 8;
fn slot(f:*mut u64, i:usize)->u64 { unsafe { f.add(i).read_volatile() } }
fn set(f:*mut u64, i:usize, v:u64) { unsafe { f.add(i).write_volatile(v) } }

#[derive(Clone, Copy)]
struct Block { live:bool, pages:u8, base:u32, bytes:u32, generation:u16, leases:[Option<Lease>;MAX_BLOCK_PAGES] }
impl Block { const fn empty()->Self { Self{live:false,pages:0,base:0,bytes:0,generation:0,leases:[None;MAX_BLOCK_PAGES]} } }
#[derive(Clone, Copy)]
struct Descriptor { live:bool, base:u32, limit:u32, base_set:bool, limit_set:bool }
impl Descriptor { const fn empty()->Self { Self{live:false,base:0,limit:0,base_set:false,limit_set:false} } }
struct State { active:bool, owner_cr3:u64, blocks:[Block;MAX_BLOCKS], descriptors:[Descriptor;16], next_generation:u16, scenario:u32, baseline:(usize,usize,usize), calls:u16 }
impl State { const fn new()->Self { Self{active:false,owner_cr3:0,blocks:[Block::empty();MAX_BLOCKS],descriptors:[Descriptor::empty();16],next_generation:1,scenario:0,baseline:(0,0,0),calls:0} } }
static mut STATE:State=State::new();
static mut USED:[bool; (r10::R11_DYNAMIC_END-r10::R11_DYNAMIC_BASE) as usize / PAGE_SIZE as usize]=[false; (r10::R11_DYNAMIC_END-r10::R11_DYNAMIC_BASE) as usize / PAGE_SIZE as usize];

pub fn start(plan:&Plan, scenario:u32, cr3:u64)->bool {
    if plan.object_count!=2 || plan.entry_address!=IMAGE_BASE || scenario>6 { return false; }
    if unsafe { exceptions::gui22_load_ldt() }.is_err() { return false; }
    unsafe { core::ptr::addr_of_mut!(STATE).write(State::new()); }
    unsafe { let s=&mut *core::ptr::addr_of_mut!(STATE); s.active=true; s.owner_cr3=cr3; s.scenario=scenario; s.baseline=memory::counts(); }
    crate::serial::line("GUI22|LDT|HARDWARE-LOADED|PASS");
    let counts=memory::counts();crate::serial::hex("GUI22|RESOURCE|BASELINE-FREE|",counts.0 as u64);crate::serial::hex("GUI22|RESOURCE|BASELINE-OWNED|",counts.1 as u64);crate::serial::hex("GUI22|RESOURCE|BASELINE-MAPPED|",counts.2 as u64);
    true
}

/// Return true only for a valid, resumable DPMI service call.
pub fn dispatch(frame:*mut u64)->bool {
    let s=unsafe{&mut *core::ptr::addr_of_mut!(STATE)};
    let cr3:u64; unsafe{core::arch::asm!("mov {}, cr3",out(reg)cr3,options(nomem,nostack,preserves_flags))};
    if !s.active || s.owner_cr3&!0xfff!=cr3&!0xfff || slot(frame,18) as u16 != 0x3b || slot(frame,18)&3!=3 || slot(frame,21) as u16!=0x1b || slot(frame,19)&((1<<9)|(3<<12))!=0 || slot(frame,20)<r11::stack_low() as u64 || slot(frame,20)>r11::stack_top() as u64 || slot(frame,17)<IMAGE_BASE as u64 || slot(frame,17)>=IMAGE_BASE as u64+0x2000 {
        crate::serial::line("GUI22|TRAP|EXECUTION-STATE|REJECTED"); return false;
    }
    if slot(frame,15)!=49 || slot(frame,16)!=0 { crate::serial::line("GUI22|TRAP|INVALID-PROVENANCE"); return false; }
    let ax=slot(frame,14) as u16; let bx=slot(frame,13) as u16; let cx=slot(frame,12) as u16; let dx=slot(frame,11) as u16; let si=slot(frame,9) as u16; let di=slot(frame,8) as u16;
    s.calls=s.calls.saturating_add(1);if s.calls>128{crate::serial::line("GUI22|BUDGET|EXHAUSTED|CONTAINED");return false;}
    crate::serial::hex("GUI22|CALL|NUMBER|",s.calls as u64);crate::serial::hex("GUI22|CALL|AX-IN|",ax as u64);crate::serial::hex("GUI22|CALL|BX-IN|",bx as u64);crate::serial::hex("GUI22|CALL|CX-IN|",cx as u64);crate::serial::hex("GUI22|CALL|DX-IN|",dx as u64);crate::serial::hex("GUI22|CALL|SI-IN|",si as u64);crate::serial::hex("GUI22|CALL|DI-IN|",di as u64);crate::serial::hex("GUI22|CALL|CPL|",slot(frame,18)&3);crate::serial::hex("GUI22|CALL|CR3|",cr3);
    let mut success=true; let mut error=0u16;
    match ax {
        0x0400 => { setlow(frame,14,0x0100); setlow(frame,13,0); setlow(frame,12,0); setlow(frame,11,0); setlow(frame,10,0); setlow(frame,9,0); setlow(frame,8,0); }
        0x0003 => { setlow(frame,14,8); }
        0x0000 => {
            let count=cx as usize;
            if count==0 || count>MAX_DESCRIPTORS { success=false; error=ERR_INVALID_VALUE; }
            else if let Some(start)=(1..=16-count).find(|&i| s.descriptors[i..i+count].iter().all(|d|!d.live)) {
                // A newly allocated selector exists in the LDT but stays not-present
                // until both base and limit have been supplied and ownership-checked.
                for i in start..start+count { s.descriptors[i]=Descriptor{live:true,..Descriptor::empty()}; write_descriptor(i,&s.descriptors[i]); }
                setlow(frame,14,((start as u16)<<3)|7);
            } else { success=false; error=0x8011; }
        }
        0x0001 => { let i=selector_index(bx); if let Some(i)=i.filter(|i|s.descriptors[*i].live) { exceptions::gui22_clear_loaded_selector(bx); s.descriptors[i]=Descriptor::empty(); let _=exceptions::gui22_ldt_write(i,0); } else {success=false;error=ERR_INVALID_SELECTOR;} }
        0x0006 => { let i=selector_index(bx); if let Some(i)=i.filter(|i|s.descriptors[*i].live) { let d=s.descriptors[i]; setlow(frame,12,(d.base>>16) as u16); setlow(frame,11,d.base as u16); } else {success=false;error=ERR_INVALID_SELECTOR;} }
        0x0007 | 0x0008 => {
            let i=selector_index(bx);
            if let Some(i)=i.filter(|i|s.descriptors[*i].live) {
                let value=((cx as u32)<<16)|dx as u32;
                let d=&mut s.descriptors[i];
                let old=*d;
                if ax==0x0007 { d.base=value; d.base_set=true; } else { d.limit=value; d.limit_set=true; }
                let base=d.base;let limit=d.limit;let both=d.base_set&&d.limit_set;
                let end=(base as u64).checked_add(limit as u64);
                if limit>0x000f_ffff || end.is_none() || end.is_some_and(|last|last>u32::MAX as u64) || (ax==0x0007&&!point_owned(s,base)) || (both&&!span_owned(s,base,limit)) { s.descriptors[i]=old;write_descriptor(i,&old);success=false;error=ERR_INVALID_VALUE; }
                else { write_descriptor(i,&s.descriptors[i]); exceptions::gui22_reload_selector(bx); }
            } else {success=false;error=ERR_INVALID_SELECTOR;}
        }
        0x0501 => { let bytes=((bx as u32)<<16)|cx as u32; match allocate(s,bytes) { Ok((base,handle))=>{setlow(frame,13,(base>>16) as u16);setlow(frame,12,base as u16);setlow(frame,9,(handle>>16) as u16);setlow(frame,8,handle as u16);},Err(e)=>{success=false;error=e;} } }
        0x0502 => { let handle=((si as u32)<<16)|di as u32; if free(s,handle).is_err(){success=false;error=ERR_INVALID_VALUE;} }
        _=>{success=false;error=0x8001;}
    }
    let flags=slot(frame,19);
    if success { set(frame,19,flags&!1); } else { setlow(frame,14,error); set(frame,19,flags|1); }
    crate::serial::hex("GUI22|CALL|AX-OUT|",slot(frame,14)&0xffff);crate::serial::hex("GUI22|CALL|BX-OUT|",slot(frame,13)&0xffff);crate::serial::hex("GUI22|CALL|CX-OUT|",slot(frame,12)&0xffff);crate::serial::hex("GUI22|CALL|SI-OUT|",slot(frame,9)&0xffff);crate::serial::hex("GUI22|CALL|DI-OUT|",slot(frame,8)&0xffff);crate::serial::hex("GUI22|CALL|CF-OUT|",slot(frame,19)&1);
    true
}

fn setlow(f:*mut u64,i:usize,v:u16){ let old=slot(f,i); set(f,i,(old&!0xffff)|v as u64); }
fn selector_index(sel:u16)->Option<usize>{ if sel&7!=7 || sel&4==0 {None} else {let i=(sel>>3) as usize;(i>0&&i<16).then_some(i)} }
fn write_descriptor(i:usize,d:&Descriptor){
    if !d.live {let _=exceptions::gui22_ldt_write(i,0);return;}
    let b=d.base as u64;let l=d.limit as u64;
    let access=if d.base_set&&d.limit_set {0xf2u64} else {0x72u64};
    let raw=(l&0xffff)|((b&0xffff)<<16)|(((b>>16)&0xff)<<32)|(access<<40)|(((l>>16)&0xf)<<48)|(1<<54)|(((b>>24)&0xff)<<56);
    let _=exceptions::gui22_ldt_write(i,raw);
}
fn span_owned(s:&State,base:u32,limit:u32)->bool{let end=base as u64+limit as u64+1;s.blocks.iter().any(|b|b.live&&base>=b.base&&end<=b.base as u64+b.bytes as u64)}
fn point_owned(s:&State,base:u32)->bool{s.blocks.iter().any(|b|b.live&&base>=b.base&&(base as u64)<b.base as u64+b.bytes as u64)}
fn allocate(s:&mut State,bytes:u32)->Result<(u32,u32),u16>{
    if bytes==0{return Err(ERR_INVALID_VALUE)};let pages=(bytes as u64+PAGE_SIZE-1)/PAGE_SIZE;if pages>MAX_BLOCK_PAGES as u64||s.blocks.iter().filter(|b|b.live).map(|b|b.pages as usize).sum::<usize>()+pages as usize>MAX_TOTAL_PAGES{return Err(ERR_NO_MEMORY)};
    let slot=s.blocks.iter().position(|b|!b.live).ok_or(ERR_NO_MEMORY)?;
    let start=unsafe{let used=&mut *core::ptr::addr_of_mut!(USED);(0..used.len()).find(|&i|i+pages as usize<=used.len()&&used[i..i+pages as usize].iter().all(|x|!*x)).ok_or(ERR_NO_MEMORY)?};
    let base=r10::R11_DYNAMIC_BASE+(start as u32)*PAGE_SIZE as u32;let mut b=Block::empty();b.live=true;b.pages=pages as u8;b.base=base;b.bytes=bytes;b.generation=s.next_generation.max(1);s.next_generation=s.next_generation.wrapping_add(1).max(1);
    for p in 0..pages as usize { let lease=match memory::acquire(OWNER){Ok((l,_,_))=>l,Err(_)=>{for j in (0..p).rev(){let _=r10::unmap_r11_dynamic_page(base+j as u32*4096,b.leases[j].unwrap());}return Err(ERR_NO_MEMORY)}}; if r10::map_r11_dynamic_page(base+p as u32*4096,lease).is_err(){let _=memory::release(lease);for j in (0..p).rev(){let _=r10::unmap_r11_dynamic_page(base+j as u32*4096,b.leases[j].unwrap());}return Err(ERR_NO_MEMORY)} b.leases[p]=Some(lease); }
    unsafe{let used=&mut *core::ptr::addr_of_mut!(USED);for x in &mut used[start..start+pages as usize]{*x=true;}}
    let generation=b.generation;s.blocks[slot]=b;Ok((base,((generation as u32)<<16)|(slot as u32+1)))
}
fn free(s:&mut State,handle:u32)->Result<(),()>{let slot=(handle as u16).checked_sub(1).ok_or(())? as usize;let generation=(handle>>16) as u16;if slot>=MAX_BLOCKS||!s.blocks[slot].live||s.blocks[slot].generation!=generation{return Err(())}let b=s.blocks[slot];if s.descriptors.iter().any(|d|d.live&&d.base_set&&d.limit_set&&d.base as u64<=b.base as u64+b.bytes as u64-1&&(d.base as u64+d.limit as u64)>=b.base as u64){return Err(())}for p in (0..b.pages as usize).rev(){r10::unmap_r11_dynamic_page(b.base+p as u32*4096,b.leases[p].unwrap()).map_err(|_|())?;}let start=((b.base-r10::R11_DYNAMIC_BASE)/4096) as usize;unsafe{let used=&mut *core::ptr::addr_of_mut!(USED);for x in &mut used[start..start+b.pages as usize]{*x=false;}}s.blocks[slot]=Block::empty();Ok(())}

pub fn cleanup()->bool{let s=unsafe{&mut *core::ptr::addr_of_mut!(STATE)};if !s.active{return false}for d in 1..16{if s.descriptors[d].live{exceptions::gui22_clear_loaded_selector(((d as u16)<<3)|7);s.descriptors[d]=Descriptor::empty();let _=exceptions::gui22_ldt_write(d,0);}}for i in (0..MAX_BLOCKS).rev(){if s.blocks[i].live{let handle=((s.blocks[i].generation as u32)<<16)|(i as u32+1);if free(s,handle).is_err(){crate::serial::line("GUI22|RESOURCE|RELEASE|FAIL");}}}exceptions::gui22_unload_ldt();s.active=false;let counts=memory::counts();crate::serial::hex("GUI22|RESOURCE|FREE|",counts.0 as u64);crate::serial::hex("GUI22|RESOURCE|OWNED|",counts.1 as u64);crate::serial::hex("GUI22|RESOURCE|MAPPED|",counts.2 as u64);let clean=s.baseline==counts;crate::serial::line(if clean{"GUI22|RESOURCE|CLEANUP|PASS"}else{"GUI22|RESOURCE|CLEANUP|FAIL"});clean}

pub fn validate_terminal(vector:u64,error:u64,eax:u32,cr2:u64)->bool{
    let scenario=unsafe{(*core::ptr::addr_of!(STATE)).scenario};
    if scenario==5 || scenario==6 {
        let fault_ok=if scenario==5 { (vector==13&&error==0)||(vector==14&&error==4&&cr2>=r10::R11_DYNAMIC_BASE as u64&&cr2<r10::R11_DYNAMIC_END as u64&&r10::r11_leaf_pte(cr2 as u32)&1==0)||(vector==14&&error==5&&cr2==0&&r10::r11_leaf_pte(0)&4==0) } else {
            vector==14&&error==4&&cr2>=r10::R11_DYNAMIC_BASE as u64&&cr2<r10::R11_DYNAMIC_END as u64&&r10::r11_leaf_pte(cr2 as u32)&1==0
        };
        if !fault_ok { return false; }
        crate::serial::hex("GUI22|NEGATIVE|VECTOR|",vector);
        crate::serial::hex("GUI22|NEGATIVE|ERROR|",error);
        crate::serial::hex("GUI22|NEGATIVE|CR2|",cr2);
        let dos_ok=super::gui21::validate_gui22_fault();
        let clean=cleanup();
        if scenario==5 { crate::serial::line(if vector==13{"GUI22|NEGATIVE|EXPECTED-GP|PASS"}else if error==5{"GUI22|NEGATIVE|SELECTOR-CLEARED|SUPERVISOR-PAGE-DENIED|PASS"}else{"GUI22|NEGATIVE|SEGMENT-RANGE|UNMAPPED-PAGE-FAULT|PASS"}); }
        else { crate::serial::line("GUI22|NEGATIVE|RELEASED-MAPPING|EXPECTED-PF|PASS"); }
        return fault_ok&&dos_ok&&clean;
    }
    let ok=vector==33&&error==0&&eax as u8==46&&scenario==4;
    let dos_ok=super::gui21::validate_terminal(vector,error,eax);
    cleanup()&&ok&&dos_ok
}
