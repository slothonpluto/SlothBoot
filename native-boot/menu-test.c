// Host smoke tests for the production menu with a simulated GOP and EFI volume.
// No disks, OS loaders, firmware variables or privileged calls are involved.
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#undef NULL
#define EFIAPI __attribute__((ms_abi))
#include "main.c"

static EFI_INPUT_KEY *keys;
static unsigned presses, frames, texts, loads, boots, scans, allocs, cursor;
static int no_graphics, empty, fail_alloc, fail_blt, deny;
static EFI_GUID graphics_guid=EFI_GRAPHICS_OUTPUT_PROTOCOL_GUID;
static EFI_DEVICE_PATH_PROTOCOL end_node={END_DEVICE_PATH_TYPE,END_ENTIRE_DEVICE_PATH_SUBTYPE,{4,0}};
static EFI_GRAPHICS_OUTPUT_MODE_INFORMATION info={.HorizontalResolution=1280,.VerticalResolution=800};
static EFI_GRAPHICS_OUTPUT_PROTOCOL_MODE mode={.Info=&info};
static EFI_FILE_PROTOCOL root,file;
static EFI_LOADED_IMAGE_PROTOCOL loaded_image={.DeviceHandle=&root};
static char launched[96],text_log[8192];
static int text_len;

static EFI_STATUS EFIAPI allocate(EFI_MEMORY_TYPE type,UINTN size,VOID **out) {
    assert(type==EfiLoaderData);
    if(fail_alloc && size>4096) return EFI_OUT_OF_RESOURCES;
    *out=malloc(size); assert(*out); ++allocs;
    return EFI_SUCCESS;
}
static EFI_STATUS EFIAPI release(VOID *p) {
    assert(p && allocs); --allocs; free(p); return EFI_SUCCESS;
}
static EFI_STATUS EFIAPI volume(EFI_SIMPLE_FILE_SYSTEM_PROTOCOL *this, EFI_FILE_PROTOCOL **out) {
    (void)this; *out=&root; return EFI_SUCCESS;
}
static EFI_SIMPLE_FILE_SYSTEM_PROTOCOL fs={.OpenVolume=volume};
static EFI_STATUS EFIAPI open_file(EFI_FILE_PROTOCOL *this,EFI_FILE_PROTOCOL **out,
                                    CHAR16 *path,UINT64 flags,UINT64 attrs) {
    assert(this==&root && flags==EFI_FILE_MODE_READ && !attrs && path);
    if(empty) return EFI_NOT_FOUND;
    *out=&file; return EFI_SUCCESS;
}
static EFI_STATUS EFIAPI close_file(EFI_FILE_PROTOCOL *this) {
    assert(this==&root||this==&file); return EFI_SUCCESS;
}
static EFI_STATUS EFIAPI search(EFI_LOCATE_SEARCH_TYPE type,EFI_GUID *id,VOID *key,UINTN *n,EFI_HANDLE **out) {
    assert(type==ByProtocol && !memcmp(id,&fs_guid,sizeof(*id)) && !key);
    ++scans; *n=1;
    allocate(EfiLoaderData,sizeof(EFI_HANDLE),(VOID **)out); (*out)[0]=&root;
    return EFI_SUCCESS;
}
static EFI_STATUS EFIAPI blt(EFI_GRAPHICS_OUTPUT_PROTOCOL *this,EFI_GRAPHICS_OUTPUT_BLT_PIXEL *p,
    EFI_GRAPHICS_OUTPUT_BLT_OPERATION op,UINTN sx,UINTN sy,UINTN dx,UINTN dy,UINTN w,UINTN h,UINTN pitch) {
    assert(this && p && op==EfiBltBufferToVideo && !sx && !sy && !dx && !dy);
    assert(w==info.HorizontalResolution && h==info.VerticalResolution && pitch==w*4);
    assert(p[0].Green==8 && p[0].Blue==3 && p[0].Red==1);
    assert(p[(h*14/100)*w].Green==(EDGE>>8&255));
    ++frames;
    return fail_blt?EFI_DEVICE_ERROR:EFI_SUCCESS;
}
static EFI_GRAPHICS_OUTPUT_PROTOCOL graphics={.Blt=blt,.Mode=&mode};
static EFI_STATUS EFIAPI protocol(EFI_HANDLE handle,EFI_GUID *id,VOID **out) {
    (void)handle;
    if(!memcmp(id,&loaded_guid,sizeof(*id))) *out=&loaded_image;
    else if(!memcmp(id,&fs_guid,sizeof(*id))) *out=&fs;
    else if(!memcmp(id,&path_guid,sizeof(*id))) *out=&end_node;
    else if(!no_graphics && !memcmp(id,&graphics_guid,sizeof(*id))) *out=&graphics;
    else return EFI_NOT_FOUND;
    return EFI_SUCCESS;
}
static EFI_STATUS EFIAPI locate(EFI_GUID *id,VOID *key,VOID **out) {return protocol(key,id,out);}
static EFI_STATUS EFIAPI load(BOOLEAN policy,EFI_HANDLE parent,EFI_DEVICE_PATH_PROTOCOL *dev,VOID *src,UINTN len,EFI_HANDLE *child) {
    assert(!policy && parent==self && dev && !src && !len && presses);
    assert(keys[presses-1].UnicodeChar==CHAR_CARRIAGE_RETURN);
    assert(dev->Type==MEDIA_DEVICE_PATH && dev->SubType==MEDIA_FILEPATH_DP);
    narrow(launched,sizeof launched,(CHAR16 *)((UINT8 *)dev+4));
    ++loads;
    if(deny) return EFI_ACCESS_DENIED;
    *child=&file; return EFI_SUCCESS;
}
static EFI_STATUS EFIAPI start(EFI_HANDLE handle,UINTN *size,CHAR16 **data) {
    assert(!allocs && handle==&file && !size && !data); ++boots; return EFI_SUCCESS;
}
static EFI_STATUS EFIAPI wait_for_key(UINTN n,EFI_EVENT *ev,UINTN *idx) {
    assert(n==1 && ev && presses<32 && !allocs);
    *idx=0; return EFI_SUCCESS;
}
static EFI_STATUS EFIAPI read_key(EFI_SIMPLE_TEXT_INPUT_PROTOCOL *in,EFI_INPUT_KEY *k) {
    assert(in); *k=keys[presses++]; assert(k->ScanCode || k->UnicodeChar); return EFI_SUCCESS;
}
static EFI_STATUS EFIAPI say_text(EFI_SIMPLE_TEXT_OUTPUT_PROTOCOL *out,CHAR16 *msg) {
    assert(out); ++texts;
    while(*msg && text_len<8191) text_log[text_len++]=(char)*msg++;
    text_log[text_len]=0; return EFI_SUCCESS;
}
static EFI_STATUS EFIAPI set_attr(EFI_SIMPLE_TEXT_OUTPUT_PROTOCOL *out,UINTN a) {
    (void)out; (void)a; return EFI_SUCCESS;
}
static EFI_STATUS EFIAPI clear(EFI_SIMPLE_TEXT_OUTPUT_PROTOCOL *out) { (void)out; return EFI_SUCCESS; }
static EFI_STATUS EFIAPI enable(EFI_SIMPLE_TEXT_OUTPUT_PROTOCOL *out,BOOLEAN on) {
    (void)out; cursor=on; return EFI_SUCCESS;
}
static EFI_STATUS EFIAPI watchdog(UINTN t,UINT64 code,UINTN sz,CHAR16 *data) {
    assert(!t && !code && !sz && !data); return EFI_SUCCESS;
}

static void run(EFI_INPUT_KEY *seq) {
    EFI_SIMPLE_TEXT_INPUT_PROTOCOL in={.ReadKeyStroke=read_key};
    EFI_SIMPLE_TEXT_OUTPUT_PROTOCOL out={.OutputString=say_text,.SetAttribute=set_attr,
        .ClearScreen=clear,.EnableCursor=enable};
    EFI_BOOT_SERVICES svc={.HandleProtocol=protocol,.LocateProtocol=locate,.LocateHandleBuffer=search,
        .AllocatePool=allocate,.FreePool=release,.LoadImage=load,.StartImage=start,.WaitForEvent=wait_for_key,
        .SetWatchdogTimer=watchdog};
    EFI_SYSTEM_TABLE table={.BootServices=&svc,.ConIn=&in,.ConOut=&out,.ConsoleOutHandle=&out};
    root.Open=open_file; file.Close=root.Close=close_file;
    keys=seq; presses=frames=texts=loads=boots=scans=0; launched[0]=text_log[0]=0; text_len=0;
    own_known=FALSE; own_fs=NULL;
    assert(efi_main(&table,&table)==EFI_SUCCESS && cursor && !allocs);
    assert(!keys[presses].ScanCode && !keys[presses].UnicodeChar);
}
#define KEY(n) {SCAN_##n,0}
#define ENTER {0,CHAR_CARRIAGE_RETURN}
#define PLAY(...) run((EFI_INPUT_KEY[]){__VA_ARGS__,{0,0}})
int main(void) {
    PLAY(KEY(ESC));
    assert(count==8 && !loads && frames==1 && !texts);
    PLAY(KEY(DOWN),KEY(RIGHT),ENTER,KEY(F1),ENTER,ENTER,KEY(ESC));
    assert(boots==1 && loads==1 && !strcmp(launched,"\\EFI\\ubuntu\\shimx64.efi"));
    PLAY(KEY(UP),ENTER,KEY(ESC));
    assert(boots==1 && !strcmp(launched,"\\EFI\\SlothBoot\\OS.EFI"));
    PLAY(KEY(PAGE_DOWN),ENTER,KEY(ESC));
    assert(boots==1 && !strcmp(launched,"\\EFI\\systemd\\systemd-bootx64.efi"));
    PLAY(KEY(END),KEY(PAGE_UP),KEY(HOME),KEY(DOWN),{0,'r'},ENTER,KEY(ESC));
    assert(boots==1 && scans==2 && !strcmp(launched,"\\EFI\\Microsoft\\Boot\\bootmgfw.efi"));
    PLAY(KEY(LEFT),KEY(LEFT),ENTER);
    assert(!loads && frames==3);
    empty=1; PLAY(ENTER,KEY(UP),KEY(DOWN),KEY(RIGHT),ENTER,KEY(ESC));
    assert(!count && !loads && frames==3); empty=0;
    deny=1; PLAY(ENTER,KEY(ESC)); assert(loads==1 && !boots && frames==2); deny=0;
    no_graphics=1; deny=1; PLAY(KEY(DOWN),ENTER,KEY(ESC));
    assert(texts && !frames && !boots && strstr(text_log,"0x800000000000000F"));
    no_graphics=deny=0; fail_alloc=1; PLAY(KEY(ESC)); assert(texts && !frames); fail_alloc=0;
    fail_blt=1; PLAY(KEY(ESC)); assert(texts && frames==1); fail_blt=0;
    info.HorizontalResolution=640;info.VerticalResolution=480;
    PLAY(KEY(ESC)); assert(texts && !frames);
    int dims[][2]={{800,600},{1024,768},{1280,720},{1280,800},{1366,768},{1920,1080},{2560,1440},{3840,2160}};
    for (unsigned i=0;i<sizeof(dims)/sizeof(dims[0]);++i) {
        info.HorizontalResolution=dims[i][0]; info.VerticalResolution=dims[i][1];
        PLAY(KEY(LEFT),KEY(RIGHT),KEY(RIGHT),KEY(RIGHT),KEY(RIGHT),KEY(ESC));
        assert(frames==6 && !texts && !loads);
    }
    puts("PASS: selection, tabs, rescan, empty, paging, error, fallbacks, 8 graphics modes");
    return 0;
}
