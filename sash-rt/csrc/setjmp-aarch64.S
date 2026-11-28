/* Regex-local recovery for the base AAPCS64, without libc.
 * x19-x30 occupy 0..95, sp is at 104, and d8-d15 occupy 112..175.
 * Only the low 64 bits of v8-v15 are callee-saved in this PCS.
 * The buffer is private to these paired routines, not a libc jump ABI.
 */

.text
.p2align 2
.globl _setjmp
.globl setjmp
.type _setjmp, %function
.type setjmp, %function
_setjmp:
setjmp:
    stp x19, x20, [x0]
    stp x21, x22, [x0, #16]
    stp x23, x24, [x0, #32]
    stp x25, x26, [x0, #48]
    stp x27, x28, [x0, #64]
    stp x29, x30, [x0, #80]
    mov x2, sp
    str x2, [x0, #104]
    stp d8, d9, [x0, #112]
    stp d10, d11, [x0, #128]
    stp d12, d13, [x0, #144]
    stp d14, d15, [x0, #160]
    mov w0, wzr
    ret
.size setjmp, .-setjmp
.size _setjmp, .-_setjmp

.p2align 2
.globl longjmp
.globl __longjmp_chk
.type longjmp, %function
.type __longjmp_chk, %function
longjmp:
__longjmp_chk:
    ldp x19, x20, [x0]
    ldp x21, x22, [x0, #16]
    ldp x23, x24, [x0, #32]
    ldp x25, x26, [x0, #48]
    ldp x27, x28, [x0, #64]
    ldp x29, x30, [x0, #80]
    ldr x2, [x0, #104]
    ldp d8, d9, [x0, #112]
    ldp d10, d11, [x0, #128]
    ldp d12, d13, [x0, #144]
    ldp d14, d15, [x0, #160]
    mov sp, x2
    cmp w1, #0
    cinc w0, w1, eq
    ret
.size longjmp, .-longjmp
.size __longjmp_chk, .-__longjmp_chk

.section .note.GNU-stack,"",%progbits
