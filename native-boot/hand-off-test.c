// VM-only payload: send a success marker to QEMU's debug console.
#include <Uefi.h>
EFI_STATUS EFIAPI efi_main(EFI_HANDLE image, EFI_SYSTEM_TABLE *table) {
    const char *message = "SLOTHBOOT_HANDOFF_OK\n";
    (void)image;
    table->ConOut->OutputString(table->ConOut, L"SlothBoot native handoff succeeded.\r\n");
    while (*message) {
        __asm__ volatile ("outb %0, %1" : : "a" ((UINT8)*message++), "Nd" ((UINT16)0xe9));
    }
    return EFI_SUCCESS;
}
