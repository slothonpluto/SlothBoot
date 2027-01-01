// Render a sample selection from the production renderer. Output is a PPM stream.
// This file belongs to the host tools and is never linked into the EFI image.
#include <stdio.h>
#include <stdlib.h>
#undef NULL
#include "main.c"

int main(int argc,char **argv) {
    int w=argc>1?atoi(argv[1]):1280, h=argc>2?atoi(argv[2]):800;
    int tab=argc>3?atoi(argv[3]):BOOT_TAB, selected=argc>4?atoi(argv[4]):1;
    int total=argc>5?atoi(argv[5]):6;
    const int demo[]={0,1,3,4,7,8,2,5,6};
    if(w<800 || w>5120 || h<600 || h>2880 || w*h>10000000 ||
       tab<0 || tab>=TAB_COUNT || total<0 || total>MAX_ENTRIES ||
       selected<0 || (selected && selected>=total)) return 2;
    UINT32 *pixels=calloc((size_t)w*h,sizeof(*pixels));
    if(!pixels) return 1;
    count=(UINTN)total; own_known=TRUE; own_fs=(void*)5;
    for(UINTN i=0;i<count;++i)
        entries[i]=(ENTRY){(void*)(i+1),i+1,&candidates[demo[i%9]]};
    paint(pixels,w,h,tab,(UINTN)selected,argc>6,EFI_NOT_FOUND);
    printf("P6\n%d %d\n255\n",w,h);
    for(int i=0;i<w*h;++i) {putchar(pixels[i]>>16);putchar(pixels[i]>>8);putchar(pixels[i]);}
    free(pixels);
    return ferror(stdout)?1:0;
}
