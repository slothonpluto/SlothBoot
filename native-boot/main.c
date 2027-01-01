// SlothBoot native x64 UEFI application. Original boot selection and handoff.
#include <Uefi.h>
#include <Protocol/DevicePath.h>
#include <Protocol/LoadedImage.h>
#include <Protocol/GraphicsOutput.h>
#include <Protocol/SimpleFileSystem.h>

#define MAX_ENTRIES 128
#define PAGE_SIZE 6
#define PATH_LIMIT 65536
typedef struct {
    CHAR16 *name;
    CHAR16 *path;
    BOOLEAN fallback;
    int icon;
    const char *title;
    const char *hint;
} CANDIDATE;
static CANDIDATE candidates[] = {
    {L"Windows Boot Manager", L"\\EFI\\Microsoft\\Boot\\bootmgfw.efi", FALSE, 0, "Windows",
        "Start Windows from this EFI volume."},
    {L"Ubuntu / Zorin", L"\\EFI\\ubuntu\\shimx64.efi", FALSE, 4, "Ubuntu / Zorin",
        "Start Ubuntu or Zorin with shim."},
    {L"Ubuntu / Zorin (GRUB)", L"\\EFI\\ubuntu\\grubx64.efi", FALSE, 4, "GRUB",
        "Open GRUB directly for Ubuntu or Zorin."},
    {L"Fedora", L"\\EFI\\fedora\\shimx64.efi", FALSE, 5, "Fedora",
        "Start Fedora using the shim loader."},
    {L"Debian", L"\\EFI\\debian\\shimx64.efi", FALSE, 6, "Debian",
        "Start Debian using the shim loader."},
    {L"OpenSUSE", L"\\EFI\\opensuse\\shim.efi", FALSE, 1, "openSUSE",
        "Start openSUSE using the shim loader."},
    {L"Linux systemd-boot", L"\\EFI\\systemd\\systemd-bootx64.efi", FALSE, 1, "systemd-boot",
        "Open the menu for systemd-boot."},
    {L"SlothBoot Custom Loader", L"\\EFI\\SlothBoot\\OS.EFI", FALSE, 2, "Custom loader",
        "Run OS.EFI on this volume."},
    {L"Removable EFI Loader", L"\\EFI\\BOOT\\BOOTX64.EFI", TRUE, 3, "Removable",
        "Start the EFI fallback loader."}
};
typedef struct {
    EFI_HANDLE fs;
    UINTN volume;
    CANDIDATE *candidate;
} ENTRY;
static ENTRY entries[MAX_ENTRIES];
static UINTN count;
static BOOLEAN limited;
static EFI_GUID fs_guid = EFI_SIMPLE_FILE_SYSTEM_PROTOCOL_GUID;
static EFI_GUID path_guid = EFI_DEVICE_PATH_PROTOCOL_GUID;
static EFI_GUID loaded_guid = EFI_LOADED_IMAGE_PROTOCOL_GUID;
static EFI_SYSTEM_TABLE *st;
static EFI_BOOT_SERVICES *bs;
static EFI_HANDLE self, own_fs;
static BOOLEAN own_known;

#include "matrix.h"

static void say(CHAR16 *message) {
    st->ConOut->OutputString(st->ConOut, message);
}
static void color(UINTN fg, UINTN bg) {
    st->ConOut->SetAttribute(st->ConOut, EFI_TEXT_ATTR(fg, bg));
}
static void number(UINTN n) {
    CHAR16 digits[24];
    UINTN i = 23;
    digits[i] = 0;
    do { digits[--i] = (CHAR16)(L'0' + n % 10); n /= 10; } while (n && i);
    say(&digits[i]);
}
static void hex_status(EFI_STATUS n) {
    CHAR16 digits[17];
    UINTN i;
    for (i = 0; i < 16; ++i) {
        UINTN d = (n >> ((15-i)*4)) & 15;
        digits[i] = (CHAR16)(d < 10 ? L'0'+d : L'A'+d-10);
    }
    digits[16] = 0;
    say(L"0x"); say(digits);
}
static void copy_bytes(UINT8 *dest, const UINT8 *src, UINTN amount) {
    UINTN i;
    for (i=0; i<amount; ++i) dest[i]=src[i];
}
static BOOLEAN exists(EFI_FILE_PROTOCOL *root, CHAR16 *path) {
    EFI_FILE_PROTOCOL *file = NULL;
    EFI_STATUS status = root->Open(root, &file, path, EFI_FILE_MODE_READ, 0);
    if (EFI_ERROR(status) || file == NULL) return FALSE;
    file->Close(file);
    return TRUE;
}
static void discover(void) {
    EFI_HANDLE *handles = NULL;
    UINTN n = 0, i, j;
    count = 0;
    limited = FALSE;
    if (EFI_ERROR(bs->LocateHandleBuffer(ByProtocol, &fs_guid, NULL, &n, &handles))) return;
    for (i=0; i<n; ++i) {
        EFI_SIMPLE_FILE_SYSTEM_PROTOCOL *fs = NULL;
        EFI_FILE_PROTOCOL *root = NULL;
        if (EFI_ERROR(bs->HandleProtocol(handles[i], &fs_guid, (VOID **)&fs))) continue;
        if (EFI_ERROR(fs->OpenVolume(fs, &root))) continue;
        for (j=0; j<sizeof(candidates)/sizeof(candidates[0]); ++j) {
            // Never launch our own default removable entry. If own device is unknown,
            // omit every fallback entry rather than risk recursively launching this app.
            if (candidates[j].fallback && (!own_known || handles[i] == own_fs)) continue;
            if (!exists(root, candidates[j].path)) continue;
            if (count == MAX_ENTRIES) { limited = TRUE; break; }
            entries[count].fs = handles[i];
            entries[count].volume = i+1;
            entries[count].candidate = &candidates[j];
            ++count;
        }
        root->Close(root);
        if (limited) break;
    }
    if (handles != NULL) bs->FreePool(handles);
}
// Create a complete device path (filesystem hardware path + file node + end).
// A full path allows the child loader to access its own volume and companion files.
static EFI_STATUS full_path(ENTRY *entry, EFI_DEVICE_PATH_PROTOCOL **result) {
    EFI_DEVICE_PATH_PROTOCOL *base = NULL;
    UINT8 *source, *buffer = NULL, *node;
    UINTN offset=0, chars=0, node_size, total;
    EFI_STATUS status = bs->HandleProtocol(entry->fs, &path_guid, (VOID **)&base);
    if (EFI_ERROR(status) || base == NULL) return EFI_NOT_FOUND;
    source=(UINT8 *)base;
    for (;;) {
        UINTN length;
        if (offset > PATH_LIMIT-4) return EFI_COMPROMISED_DATA;
        node=source+offset;
        length=(UINTN)node[2] | ((UINTN)node[3]<<8);
        if (length < 4 || length > PATH_LIMIT-offset) return EFI_COMPROMISED_DATA;
        if (node[0] == END_DEVICE_PATH_TYPE) {
            if (node[1] != END_ENTIRE_DEVICE_PATH_SUBTYPE || length != 4) return EFI_UNSUPPORTED;
            break;
        }
        offset+=length;
    }
    while (entry->candidate->path[chars]) ++chars;
    node_size=4+(chars+1)*sizeof(CHAR16);
    if (node_size > 65535 || offset > PATH_LIMIT-node_size-4) return EFI_BAD_BUFFER_SIZE;
    total=offset+node_size+4;
    status=bs->AllocatePool(EfiLoaderData,total,(VOID **)&buffer);
    if (EFI_ERROR(status)) return status;
    copy_bytes(buffer, source, offset);
    node=buffer+offset;
    node[0]=MEDIA_DEVICE_PATH; node[1]=MEDIA_FILEPATH_DP;
    node[2]=(UINT8)node_size; node[3]=(UINT8)(node_size>>8);
    copy_bytes(node+4,(UINT8 *)entry->candidate->path,(chars+1)*sizeof(CHAR16));
    node+=node_size;
    node[0]=END_DEVICE_PATH_TYPE; node[1]=END_ENTIRE_DEVICE_PATH_SUBTYPE;
    node[2]=4; node[3]=0;
    *result=(EFI_DEVICE_PATH_PROTOCOL *)buffer;
    return EFI_SUCCESS;
}
static EFI_STATUS launch(ENTRY *entry) {
    EFI_HANDLE child = NULL;
    EFI_DEVICE_PATH_PROTOCOL *device_path = NULL;
    EFI_STATUS status = full_path(entry,&device_path);
    if (EFI_ERROR(status)) return status;
    // Let firmware enforce signature policy; never bypass a failed LoadImage.
    status=bs->LoadImage(FALSE,self,device_path,NULL,0,&child);
    bs->FreePool(device_path);
    if (EFI_ERROR(status)) {
        if (child != NULL) bs->UnloadImage(child);
        return status;
    }
    if (child == NULL) return EFI_LOAD_ERROR;
    color(EFI_LIGHTGRAY,EFI_BLACK);
    st->ConOut->ClearScreen(st->ConOut);
    status=bs->StartImage(child,NULL,NULL);
    // Firmware normally unloads a returning EFI application; do not unload it twice.
    return status;
}
static void render_text(UINTN selected, BOOLEAN returned, EFI_STATUS status) {
    UINTN i, first=(selected/PAGE_SIZE)*PAGE_SIZE;
    color(EFI_LIGHTGREEN,EFI_BLACK);
    st->ConOut->ClearScreen(st->ConOut);
    say(L"\r\n   S L O T H B O O T\r\n   NATIVE UEFI BOOT MANAGER / 0.2\r\n");
    color(EFI_LIGHTGRAY,EFI_BLACK);
    say(L"   Select a loader to start. No automatic boot.\r\n\r\n");
    if (!count) say(L"   No supported EFI loader found. Check attached drives.\r\n");
    for (i=first; i<count && i<first+PAGE_SIZE; ++i) {
        ENTRY *e=&entries[i];
        color(i==selected ? EFI_BLACK : EFI_LIGHTGREEN, i==selected ? EFI_GREEN : EFI_BLACK);
        say(i==selected ? L" > " : L"   ");
        say(e->candidate->name);
        say(L"  [volume "); number(e->volume); say(L"]");
        if (own_known && e->fs==own_fs) say(L"  [SlothBoot partition]");
        say(L"\r\n");
        color(EFI_LIGHTGRAY,EFI_BLACK);
        say(L"     "); say(e->candidate->path); say(L"\r\n");
    }
    say(L"\r\n   "); number(count); say(L" loader(s)");
    if (limited) say(L" (list limit reached)");
    say(L"\r\n   Up/Down: select | Enter: boot | R: rescan | Esc: firmware\r\n");
    if (returned) {
        color(EFI_YELLOW,EFI_BLACK);
        say(L"   Loader returned: "); hex_status(status); say(L"\r\n");
    }
}
// The menu borrows the current GOP mode and releases its drawing buffer before
// we wait for input or hand off to another loader. Recheck after every return.
static BOOLEAN render_graphics(int tab, UINTN selected, BOOLEAN returned, EFI_STATUS status) {
    static EFI_GUID gop_guid=EFI_GRAPHICS_OUTPUT_PROTOCOL_GUID;
    EFI_GRAPHICS_OUTPUT_PROTOCOL *gop=NULL;
    EFI_GRAPHICS_OUTPUT_BLT_PIXEL *pixels=NULL;
    UINTN w,h,bytes;
    EFI_STATUS result;
    if(!st->ConsoleOutHandle || EFI_ERROR(bs->HandleProtocol(st->ConsoleOutHandle,&gop_guid,(VOID **)&gop))) {
        if(EFI_ERROR(bs->LocateProtocol(&gop_guid,NULL,(VOID **)&gop))) return FALSE;
    }
    if(!gop || !gop->Blt || !gop->Mode || !gop->Mode->Info) return FALSE;
    w=gop->Mode->Info->HorizontalResolution;
    h=gop->Mode->Info->VerticalResolution;
    // Bounds also keep all renderer arithmetic in signed int range.
    if(w<800 || h<600 || w>5120 || h>2880 || w*h>10000000) return FALSE;
    bytes=w*h*sizeof(*pixels);
    if(EFI_ERROR(bs->AllocatePool(EfiLoaderData,bytes,(VOID **)&pixels)) || !pixels) return FALSE;
    paint((UINT32 *)(VOID *)pixels,(int)w,(int)h,tab,selected,returned,status);
    result=gop->Blt(gop,pixels,EfiBltBufferToVideo,0,0,0,0,w,h,w*sizeof(*pixels));
    bs->FreePool(pixels);
    return !EFI_ERROR(result);
}
static EFI_STATUS finish(EFI_STATUS result) {
    color(EFI_LIGHTGRAY,EFI_BLACK);
    st->ConOut->EnableCursor(st->ConOut,TRUE);
    st->ConOut->ClearScreen(st->ConOut);
    return result;
}
EFI_STATUS EFIAPI efi_main(EFI_HANDLE image, EFI_SYSTEM_TABLE *table) {
    EFI_LOADED_IMAGE_PROTOCOL *loaded=NULL;
    UINTN selected=0,index;
    EFI_STATUS status=EFI_SUCCESS;
    BOOLEAN returned=FALSE;
    int tab=BOOT_TAB;
    EFI_INPUT_KEY key;
    self=image; st=table; bs=table->BootServices;
    if (!st->ConIn || !st->ConOut) return EFI_UNSUPPORTED;
    if (!EFI_ERROR(bs->HandleProtocol(self,&loaded_guid,(VOID **)&loaded)) && loaded!=NULL && loaded->DeviceHandle!=NULL) {
        own_fs=loaded->DeviceHandle; own_known=TRUE;
    }
    bs->SetWatchdogTimer(0,0,0,NULL);
    st->ConOut->EnableCursor(st->ConOut,FALSE);
    discover();
    for (;;) {
        BOOLEAN graphic=render_graphics(tab,selected,returned,status);
        if(!graphic) {
            tab=BOOT_TAB;
            render_text(selected,returned,status);
        }
        // Ignore unrelated input without triggering redraws.
        for (;;) {
            EFI_STATUS input_status=bs->WaitForEvent(1,&st->ConIn->WaitForKey,&index);
            if (EFI_ERROR(input_status)) return finish(input_status);
            if (EFI_ERROR(st->ConIn->ReadKeyStroke(st->ConIn,&key))) continue;
            if (key.ScanCode==SCAN_ESC) return finish(EFI_SUCCESS);
            if (key.UnicodeChar==L'r' || key.UnicodeChar==L'R') {
                discover(); selected=0; returned=FALSE; tab=BOOT_TAB; break;
            }
            if (graphic && (key.ScanCode==SCAN_LEFT || key.ScanCode==SCAN_RIGHT)) {
                tab=(tab+(key.ScanCode==SCAN_LEFT?TAB_COUNT-1:1))%TAB_COUNT; break;
            }
            if (graphic && key.ScanCode==SCAN_F1) {
                tab=tab==HELP_TAB?BOOT_TAB:HELP_TAB; break;
            }
            if (tab!=BOOT_TAB) {
                if (key.UnicodeChar!=CHAR_CARRIAGE_RETURN) continue;
                if (tab==EXIT_TAB) return finish(EFI_SUCCESS);
                tab=BOOT_TAB; break;
            }
            if (!count) continue;
            if (key.ScanCode==SCAN_UP) selected=selected?selected-1:count-1;
            else if (key.ScanCode==SCAN_DOWN) selected=(selected+1)%count;
            else if (key.ScanCode==SCAN_PAGE_UP) selected=selected>=PAGE_SIZE?selected-PAGE_SIZE:0;
            else if (key.ScanCode==SCAN_PAGE_DOWN) {
                selected+=PAGE_SIZE;
                if (selected>=count) selected=count-1;
            } else if (key.ScanCode==SCAN_HOME) selected=0;
            else if (key.ScanCode==SCAN_END) selected=count-1;
            else if (key.UnicodeChar==CHAR_CARRIAGE_RETURN) {
                status=launch(&entries[selected]);
                returned=TRUE;
                st->ConOut->EnableCursor(st->ConOut,FALSE);
                break;
            } else continue;
            returned=FALSE; break;
        }
    }
}
