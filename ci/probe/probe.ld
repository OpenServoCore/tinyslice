ENTRY(_start)
MEMORY { RAM : ORIGIN = 0x80000000, LENGTH = 1M }
SECTIONS
{
    .text : { KEEP(*(.text.start)) KEEP(*(.probes)) *(.text .text.*) } > RAM
    .rodata : { *(.rodata .rodata.* .srodata .srodata.*) } > RAM
    .data : { *(.data .data.* .sdata .sdata.*) } > RAM
    .bss (NOLOAD) : { *(.bss .bss.* .sbss .sbss.*) } > RAM
    /DISCARD/ : { *(.eh_frame .eh_frame.*) }
}
