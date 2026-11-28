/* Independent register sentinels: never inspect the jump buffer's layout.
 * Both initial and resumed returns must preserve the call-site state.
 * Deliberately dirty registers and move sp before invoking longjmp.
 */

.text
.globl exercise_jump

#if defined(__aarch64__)
.type exercise_jump, %function
.macro tag reg, n
    movz \reg, #\n
    movk \reg, #0xcafe, lsl #16
    movk \reg, #0xbeef, lsl #32
    movk \reg, #0x55aa, lsl #48
.endm
exercise_jump:
    sub sp, sp, #224
    stp x19, x20, [sp]
    stp x21, x22, [sp, #16]
    stp x23, x24, [sp, #32]
    stp x25, x26, [sp, #48]
    stp x27, x28, [sp, #64]
    stp x29, x30, [sp, #80]
    stp d8, d9, [sp, #96]
    stp d10, d11, [sp, #112]
    stp d12, d13, [sp, #128]
    stp d14, d15, [sp, #144]
    stp x0, x1, [sp, #160]
    stp x2, x3, [sp, #176]
    mov x9, sp
    str x9, [sp, #192]
    str wzr, [sp, #200]
    .irp n,19,20,21,22,23,24,25,26,27,28,29
        tag x\n, \n
    .endr
    .irp n,8,9,10,11,12,13,14,15
        tag x9, \n
        fmov d\n, x9
    .endr
    blr x2
    mov x9, sp
    ldr x10, [sp, #192]
    cmp x9, x10
    b.ne .Lbad
    .irp n,19,20,21,22,23,24,25,26,27,28,29
        tag x9, \n
        cmp x\n, x9
        b.ne .Lbad
    .endr
    .irp n,8,9,10,11,12,13,14,15
        tag x9, \n
        fmov x10, d\n
        cmp x9, x10
        b.ne .Lbad
    .endr
    ldr w9, [sp, #200]
    cbnz w9, .Lresumed
    cbnz w0, .Lbad
    mov w9, #1
    str w9, [sp, #200]
    ldr x0, [sp, #160]
    ldr w1, [sp, #168]
    ldr x2, [sp, #184]
    .irp n,19,20,21,22,23,24,25,26,27,28,29
        mov x\n, xzr
    .endr
    .irp n,8,9,10,11,12,13,14,15
        fmov d\n, xzr
    .endr
    sub sp, sp, #32
    blr x2
    brk #0
.Lresumed:
    ldr w9, [sp, #168]
    cmp w9, #0
    cinc w9, w9, eq
    cmp w0, w9
    b.ne .Lbad
    mov w0, wzr
    b .Ldone
.Lbad:
    mov w0, #1
.Ldone:
    ldp x19, x20, [sp]
    ldp x21, x22, [sp, #16]
    ldp x23, x24, [sp, #32]
    ldp x25, x26, [sp, #48]
    ldp x27, x28, [sp, #64]
    ldp x29, x30, [sp, #80]
    ldp d8, d9, [sp, #96]
    ldp d10, d11, [sp, #112]
    ldp d12, d13, [sp, #128]
    ldp d14, d15, [sp, #144]
    add sp, sp, #224
    ret

#elif defined(__x86_64__)
.type exercise_jump, @function
.macro tag reg, n
    movabs $0x55aabeefcafe0000+\n, \reg
.endm
.macro check reg, n
    tag %r10, \n
    cmp %r10, \reg
    jne .Lbad
.endm
exercise_jump:
    push %rbx
    push %rbp
    push %r12
    push %r13
    push %r14
    push %r15
    sub $56, %rsp
    mov %rdi, (%rsp)
    mov %esi, 8(%rsp)
    mov %rdx, 16(%rsp)
    mov %rcx, 24(%rsp)
    mov %rsp, 32(%rsp)
    movl $0, 40(%rsp)
    tag %rbx, 1
    tag %rbp, 2
    tag %r12, 3
    tag %r13, 4
    tag %r14, 5
    tag %r15, 6
    call *%rdx
    cmp %rsp, 32(%rsp)
    jne .Lbad
    check %rbx, 1
    check %rbp, 2
    check %r12, 3
    check %r13, 4
    check %r14, 5
    check %r15, 6
    cmpl $0, 40(%rsp)
    jne .Lresumed
    test %eax, %eax
    jne .Lbad
    movl $1, 40(%rsp)
    mov (%rsp), %rdi
    mov 8(%rsp), %esi
    mov 24(%rsp), %rax
    xor %ebx, %ebx
    xor %ebp, %ebp
    xor %r12d, %r12d
    xor %r13d, %r13d
    xor %r14d, %r14d
    xor %r15d, %r15d
    sub $32, %rsp
    call *%rax
    ud2
.Lresumed:
    mov 8(%rsp), %r10d
    test %r10d, %r10d
    jne .Lnonzero
    inc %r10d
.Lnonzero:
    cmp %r10d, %eax
    jne .Lbad
    xor %eax, %eax
    jmp .Ldone
.Lbad:
    mov $1, %eax
.Ldone:
    add $56, %rsp
    pop %r15
    pop %r14
    pop %r13
    pop %r12
    pop %rbp
    pop %rbx
    ret
#else
#error Unsupported runtime ABI test architecture.
#endif
.size exercise_jump, .-exercise_jump
.section .note.GNU-stack,"",%progbits
