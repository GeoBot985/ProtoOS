PHDRS {
  text PT_LOAD FLAGS(5);
  data PT_LOAD FLAGS(6);
  stack PT_GNU_STACK FLAGS(6);
}
SECTIONS {
  . = 0x0000008001001000;
  .text : ALIGN(4096) { *(.text._start) *(.text .text.*) } :text
  .rodata : ALIGN(4096) { *(.rodata .rodata.*) } :text
  .data : ALIGN(4096) { *(.data .data.*) } :data
  .bss : ALIGN(4096) { *(.bss .bss.* COMMON) } :data
  /DISCARD/ : { *(.comment) *(.note*) *(.eh_frame*) }
}
