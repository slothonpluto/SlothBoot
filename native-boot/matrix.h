// Freestanding interface for the native picker. A single off-screen pass produces
// BGRX pixels for GOP. No filesystem, installed fonts or graphics driver needed.
#ifndef SLOTH_MATRIX_H
#define SLOTH_MATRIX_H
#include "matrix-font.h"

enum { MAIN_TAB, BOOT_TAB, INFO_TAB, HELP_TAB, EXIT_TAB, TAB_COUNT };
static const char *const tab_names[]={"MAIN","BOOT","DETAILS","HELP","EXIT"};
static const char *const headings[]={
    "System Overview","Boot Selection","Loader Details","Keyboard Help","Exit SlothBoot"
};

#define INK       0x010803u
#define PANEL     0x020D06u
#define STRIP     0x041A0Du
#define DIM       0x15482Au
#define EDGE      0x30BB61u
#define ACCENT    0x39FF78u
#define LIME      0x6EFF88u
#define TEXT      0xADFFBCu
#define HINT      0x64CF89u

typedef struct {
    UINT32 *px;
    int w,h,body,small,pad,left,right,top,bottom,split,gap,bar,nav,foot,rule,section;
} CANVAS;
static int smaller(int a,int b) { return a<b?a:b; }
static int larger(int a,int b) { return a>b?a:b; }
static int letters(const char *s) { int n=0; while(s[n]) ++n; return n; }
static int width(const char *s,int size) { return letters(s)*6*size-size; }

static void box(CANVAS *g,int x,int y,int w,int h,UINT32 col) {
    int i,j,x1=smaller(x+w,g->w),y1=smaller(y+h,g->h);
    x=larger(x,0); y=larger(y,0);
    if (x>=x1 || y>=y1) return;
    for(j=y;j<y1;++j) {
        UINT32 *row=g->px+j*g->w;
        for(i=x;i<x1;++i) row[i]=col;
    }
}
static void frame(CANVAS *g,int x,int y,int w,int h,int r,UINT32 col) {
    box(g,x,y,w,r,col); box(g,x,y+h-r,w,r,col);
    box(g,x,y,r,h,col); box(g,x+w-r,y,r,h,col);
}
static UINT32 mix(UINT32 a,UINT32 b,int t) {
    // Interpolate independent B,G,R channels, with 0 <= t <= 256.
    return ((((a&0xff00ff)*(256-t)+(b&0xff00ff)*t)>>8)&0xff00ff) |
           ((((a&0x00ff00)*(256-t)+(b&0x00ff00)*t)>>8)&0x00ff00);
}
static void led(CANVAS *g,int x,int y,int s,UINT32 col) {
    int dx,dy;
    if(s==1) { box(g,x,y,1,1,col); return; }
    if(x<0 || y<0 || x+s>g->w || y+s>g->h) return;
    if(s==2) {
        UINT32 *p=g->px+y*g->w+x;
        p[0]=p[1]=p[g->w]=col; p[g->w+1]=mix(p[g->w+1],col,155); return;
    }
    for(dy=0;dy<s;++dy) {
        UINT32 *p=g->px+(y+dy)*g->w+x;
        for(dx=0;dx<s;++dx) {
            int u=2*dx+1-s,v=2*dy+1-s,dist=u*u+v*v;
            int t=s==3?(10-dist)*52:(s*s-dist-(s>=5?s:0))*(126/s);
            if(t>0) p[dx]= t>=256?col:mix(p[dx],col,t);
        }
    }
}
static void line(CANVAS *g,int x,int y,int s,UINT32 col,const char *str) {
    for(;*str;++str,x+=6*s) {
        int i,j;
        const UINT8 *bits=glyphs[(unsigned char)*str<128?(unsigned char)*str:'?'];
        for(i=0;i<5;++i)
            for(j=0;j<7;++j) if(bits[i]&(1<<j)) led(g,x+i*s,y+j*s,s,col);
    }
}
static void right(CANVAS *g,int x,int y,int s,UINT32 c,const char *t) {
    line(g,x-width(t,s),y,s,c,t);
}
static void center(CANVAS *g,int x,int y,int s,UINT32 c,const char *t) {
    line(g,x-width(t,s)/2,y,s,c,t);
}
static int fit(int space,int s,const char *t) {
    while(s>1 && width(t,s)>space) --s;
    return s;
}
// All input strings come from the fixed ASCII candidate table or our UI.
static int put(char *dst,int cap,int n,const char *str) {
    while(*str && n<cap-1) dst[n++]=*str++;
    dst[n]=0; return n;
}
static int digits(char *dst,int cap,int n,UINTN val,int min_len) {
    char rev[24]; int k=0;
    do { rev[k++]=(char)('0'+val%10); val/=10; } while(val || k<min_len);
    while(k && n<cap-1) dst[n++]=rev[--k];
    dst[n]=0; return n;
}
static void narrow(char *dst,int cap,const CHAR16 *src) {
    int i=0;
    for(;src[i] && i<cap-1;++i) dst[i]=src[i]<128?(char)src[i]:'?';
    dst[i]=0;
}
static void paragraph(CANVAS *g,int x,int y,int w,int bottom,int s,UINT32 col,const char *str) {
    char buf[96];
    int lim=smaller(w/(s*6),95);
    while(*str && y+7*s<=bottom && lim>0) {
        int i=0,space=0;
        while(str[i] && i<lim) { if(str[i]==' ') space=i; ++i; }
        if(str[i] && str[i]!=' ' && space) i=space;
        for(int j=0;j<i;++j) buf[j]=str[j];
        buf[i]=0; line(g,x,y,s,col,buf);
        str+=i; while(*str==' ') ++str;
        y+=12*s;
    }
}
static void mascot(CANVAS *g,int cx,int cy,int pitch) {
    int r,c;
    for(r=0;r<23;++r) for(c=0;c<37;++c) {
        char b=mask[r][c<19?c:36-c];
        int x=cx-37*pitch/2+c*pitch,y=cy-23*pitch/2+r*pitch;
        if(b==' ' || !b) continue;
        led(g,x,y,pitch,b=='#'?LIME:b=='o'?0x29D766:0x15783E);
    }
}
static void layout(CANVAS *g,int w,int h) {
    // Keep the firmware mode. Use integer-sized LEDs, including at 800x600.
    g->w=w; g->h=h;
    g->body=smaller(w/400,h/230);
    g->small=larger(2,smaller(w/492,h/288));
    g->rule=larger(1,g->body/2);
    g->pad=w/44; g->gap=w/64;
    g->left=g->pad; g->right=w-g->pad;
    g->bar=h*14/100; g->nav=h*7/100;
    g->top=g->bar+g->nav+h/30;
    g->foot=h-h/10; g->bottom=g->foot-h/30;
    g->split=w*65/100;
    g->section=g->top+h/11;
}
static void header(CANVAS *g,int tab) {
    int b=g->body,s=g->small,p=smaller(g->bar/15,(g->w*49/100)/80);
    int y=(g->bar-9*p)/2,x=g->left+3*b,ry=g->bar/2,xx,yy,i,r=g->rule;
    int tx=g->right-3*b;
    // The letter matrix shares a pitch with the inactive cells in the header.
    for(yy=0;yy<9;++yy) for(xx=0;xx<79;++xx) {
        int cell=xx%9;
        int on=cell<7 && (wordmark[xx/9][yy]&(64>>cell));
        led(g,x+xx*p,y+yy*p,p,on?ACCENT:0x042010);
    }
    line(g,tx-width("UEFI BOOT MANAGER",b),ry-8*b,b,LIME,"UEFI BOOT MANAGER");
    right(g,tx,ry+3*b,s,HINT,"x64  /  v0.2");
    box(g,0,g->bar,g->w,g->nav,STRIP);
    box(g,0,g->bar,g->w,r,EDGE); box(g,0,g->bar+g->nav-r,g->w,r,EDGE);
    for(i=0;i<TAB_COUNT;++i) {
        int a=g->left+(g->right-g->left)*i/TAB_COUNT;
        int z=g->left+(g->right-g->left)*(i+1)/TAB_COUNT;
        if(i==tab) box(g,a,g->bar,z-a,g->nav,ACCENT);
        else if(i && i!=tab+1) box(g,a,g->bar+g->nav/4,r,g->nav/2,DIM);
        center(g,(a+z)/2,g->bar+(g->nav-7*b)/2,b,i==tab?INK:TEXT,tab_names[i]);
    }
}
static void panel(CANVAS *g,int l,int hix,const char *title) {
    int w=hix-l,h=g->bottom-g->top,r=g->rule,b=g->body,offset=2*b;
    box(g,l,g->top,w,h,PANEL);
    frame(g,l,g->top,w,h,r,ACCENT);
    frame(g,l+offset,g->top+offset,w-2*offset,h-2*offset,r,EDGE);
    box(g,l+offset,g->section,w-2*offset,r,EDGE);
    line(g,l+g->pad,g->top+(g->section-g->top-7*b)/2+r,b,LIME,title);
}
// Four-pane window, Linux penguin, processor, removable drive and distro emblems.
static const UINT16 symbols[][13]={
    {0x1fbf,0x1fbf,0x1fbf,0x1fbf,0x1fbf,0x1fbf,0,0x1fbf,0x1fbf,0x1fbf,0x1fbf,0x1fbf,0x1fbf},
    {0xe0,0x1f0,0x150,0x1f0,0x318,0x208,0x60c,0xc06,0xc06,0xc06,0x160d,0x1f1f,0xffe},
    {0x2a8,0x2a8,0x7fc,0x1405,0x4e4,0x14e5,0x4e4,0x1405,0x404,0x1405,0x7fc,0x2a8,0x2a8},
    {0x3f8,0x208,0x2a8,0x208,0xffe,0x802,0x802,0x842,0x8e2,0x842,0x802,0x802,0xffe},
    {0x700,0x770,0x27c,0x60e,0xc06,0xc00,0xc13,0xc03,0xc06,0x60e,0x27c,0x770,0x700},
    {0x1f0,0x60c,0x802,0xb82,0x1041,0x1041,0x11f1,0x1049,0x1049,0x831,0x401,0x301,0xff},
    {0x3f0,0x60c,0xc06,0x8e3,0x911,0x909,0x989,0xc19,0x3f2,0x6,0xc,0x18,0x1e0},
};
static void symbol(CANVAS *g,int x,int cy,int kind,UINT32 color) {
    int pitch=smaller(g->body,(g->h/17)/13);
    for(int y=0;y<13;++y) for(int k=0;k<13;++k)
        if((symbols[kind][y]>>k)&1) led(g,x+k*pitch,cy-13*pitch/2+y*pitch,pitch,color);
}
static void help_panel(CANVAS *g,int tab,ENTRY *sel) {
    int l=g->split+g->gap+g->pad,r=g->right-g->pad;
    int s=g->small,top=g->section,base=g->bottom,h=base-top;
    int pitch=smaller((r-l)/41,(h*39/100)/23),mid=top+h*27/100;
    int rule=top+h*53/100, row=rule+(base-rule)/7;
    const char *tip="", *label="";
    panel(g,g->split+g->gap,g->right,"Item Help");
    if(tab==MAIN_TAB) {
        label="System"; tip="Find EFI files on readable volumes.";
    } else if(tab==HELP_TAB) {
        label="Navigation"; tip="Press Enter to return to Boot.";
    } else if(tab==EXIT_TAB) {
        label="Firmware"; tip="Enter exits. Use Left or Right to stay.";
    } else if(!sel) {
        label="No loaders"; tip="Attach an EFI drive and press R.";
    } else if(tab==INFO_TAB) {
        label="EFI volume"; tip="Volume numbers can change on rescan.";
    } else {
        label=sel->candidate->title; tip=sel->candidate->hint;
    }
    // Low brightness field behind the mascot.
    for(int y=-13;y<=13;++y) for(int x=-27;x<=27;++x) {
        int px=(l+r)/2+x*pitch-pitch/2,py=mid+y*pitch-pitch/2;
        if(px>=l && px+pitch<r)
            led(g,px+pitch/3,py+pitch/3,larger(1,pitch/3),0x10542B);
    }
    mascot(g,(l+r)/2,mid,pitch);
    box(g,l,rule,r-l,g->rule,DIM);
    int heading=fit(r-l,g->body,label);
    line(g,l,row,heading,LIME,label);
    int prose=row+heading*7+g->h/43;
    int detail=(base-prose>34*g->body && (r-l)/(6*g->body)>=17)?g->body:s;
    paragraph(g,l,prose,r-l,base-4*s,detail,TEXT,tip);
}
static void bottom_info(CANVAS *g,int y,ENTRY *sel,int returned,EFI_STATUS status) {
    int l=g->left+g->pad,r=g->split-g->pad,s=g->small,mid=(y+g->bottom)/2;
    char buf[96];
    box(g,g->left+2*g->body,y,g->split-g->left-4*g->body,g->rule,EDGE);
    if(returned) {
        const char *hex="0123456789ABCDEF";
        int n=put(buf,96,0,"EFI status   0x");
        for(int i=15;i>=0;--i) buf[n++]=hex[(status>>(i*4))&15];
        buf[n]=0;
        line(g,l,mid-10*s,s,LIME,EFI_ERROR(status)?"LOADER REPORTED AN ERROR":"LOADER RETURNED");
    } else {
        line(g,l,mid-10*s,s,HINT,"EFI PATH");
        if(sel) narrow(buf,96,sel->candidate->path);
        else put(buf,96,0,"No selection");
    }
    line(g,l,mid+s,fit(r-l,g->body,buf),TEXT,buf);
}
static void boot_rows(CANVAS *g,UINTN selected,int returned,EFI_STATUS status) {
    int b=g->body,s=g->small,l=g->left+g->pad,r=g->split-g->pad;
    int start=g->section+g->h/58,base=g->bottom-g->h/8;
    int rh=(base-start-g->h/64)/PAGE_SIZE;
    UINTN first=(selected/PAGE_SIZE)*PAGE_SIZE;
    char buf[96];
    int n=digits(buf,96,0,count?selected+1:0,2);
    n=put(buf,96,n," / "); n=digits(buf,96,n,count,2);
    if(limited) put(buf,96,n,"+");
    right(g,r,g->top+(g->section-g->top-7*s)/2,s,HINT,buf);
    if(!count) {
        line(g,l,start+rh/2,b,TEXT,"No EFI loaders found");
        line(g,l,start+rh+rh/2,s,HINT,"Press R to scan again.");
    }
    for(UINTN i=first;i<count && i<first+PAGE_SIZE;++i) {
        int y=start+(int)(i-first)*rh, cy=y+rh/2,hi=i==selected;
        ENTRY *e=&entries[i];
        char vol[36];
        n=put(vol,36,0,"[VOL "); n=digits(vol,36,n,e->volume,2); put(vol,36,n,"]");
        narrow(buf,96,e->candidate->name);
        int icon_x=l+8*b, text_x=icon_x+18*b;
        int vs=fit((r-l)/3,b,vol),avail=r-width(vol,vs)-text_x-3*b;
        if(width(buf,b)>avail) {
            vs=s; avail=r-width(vol,vs)-text_x-3*b;
            if(width(buf,b)>avail) { text_x-=3*b; avail+=3*b; }
        }
        int size=fit(avail,b,buf);
        if(hi) {
            box(g,g->left+5*b,y,g->split-g->left-10*b,rh-2*g->rule,ACCENT);
            line(g,l,cy-7*b/2,b,INK,"\005");
        }
        symbol(g,icon_x,cy,e->candidate->icon,hi?INK:ACCENT);
        line(g,text_x,cy-7*size/2,size,hi?INK:TEXT,buf);
        right(g,r,cy-7*vs/2,vs,hi?INK:HINT,vol);
    }
    bottom_info(g,base,count?&entries[selected]:NULL,returned,status);
}
static void pair(CANVAS *g,int index,const char *key,const char *value) {
    int l=g->left+g->pad,r=g->split-g->pad,b=g->body;
    int cy=g->section+(g->bottom-g->section)*(2*index+2)/15;
    int size=fit(r-l-width(key,b)-4*b,b,value);
    line(g,l,cy-7*b/2,b,HINT,key);
    right(g,r,cy-7*size/2,size,TEXT,value);
}
static void page(CANVAS *g,int tab,ENTRY *sel) {
    char a[96]; int n;
    int l=g->left+g->pad,r=g->split-g->pad,s=g->small,b=g->body;
    int cy=(g->section+g->bottom)/2;
    if(tab==MAIN_TAB) {
        pair(g,0,"Platform","x64 UEFI");
        n=digits(a,96,0,(UINTN)g->w,1); n=put(a,96,n," x "); digits(a,96,n,(UINTN)g->h,1);
        pair(g,1,"Display",a);
        n=digits(a,96,0,count,1); if(limited) put(a,96,n,"+");
        pair(g,2,"EFI loaders",a);
        pair(g,3,"Boot mode","Manual");
        pair(g,4,"Interface","Green dot matrix");
        pair(g,5,"SlothBoot","0.2");
    } else if(tab==INFO_TAB && sel) {
        narrow(a,96,sel->candidate->name); pair(g,0,"Loader",a);
        digits(a,96,0,sel->volume,1); pair(g,1,"EFI volume",a);
        pair(g,2,"Source",!own_known?"Unknown":sel->fs==own_fs?"SlothBoot volume":"Other volume");
        pair(g,3,"Fallback path",sel->candidate->fallback?"Yes":"No");
        bottom_info(g,g->bottom-g->h/8,sel,0,0);
    } else if(tab==HELP_TAB) {
        pair(g,0,"Left / Right","Change tab");
        pair(g,1,"Up / Down","Select loader");
        pair(g,2,"PgUp / PgDn","Change page");
        pair(g,3,"Enter","Start selection");
        pair(g,4,"R","Rescan volumes");
        pair(g,5,"Esc","Return to firmware");
    } else {
        const char *title=tab==EXIT_TAB?"Return to firmware?":"No loader selected";
        const char *tip=tab==EXIT_TAB?"Press Enter to exit.":"Press R to rescan available volumes.";
        center(g,(l+r)/2,cy-12*b,b,LIME,title);
        center(g,(l+r)/2,cy+3*b,fit(r-l,s,tip),TEXT,tip);
    }
}
static void footer(CANVAS *g,int tab) {
    const char *keys[]={"\001 \002","\003 \004","Enter","R","Esc"};
    const char *desc[]={"Tab","Select","Boot","Rescan","Exit"};
    int s=g->body,r=g->rule,cy=(g->foot+g->h)/2,w=0,x=g->left;
    if(tab!=BOOT_TAB) {desc[2]=tab==EXIT_TAB?"Exit":"Back"; desc[1]="";keys[1]="";}
    if(tab==BOOT_TAB && !count) {desc[1]=desc[2]=keys[1]=keys[2]="";}
    int items=0;
    for(int i=0;i<5;++i) if(*keys[i]) {w+=width(keys[i],s)+width(desc[i],s)+14*s; ++items;}
    int gap=(g->right-g->left-w)/(items-1);
    box(g,0,g->foot,g->w,r,EDGE);
    for(int i=0;i<5;++i) if(*keys[i]) {
        int kw=width(keys[i],s)+8*s;
        frame(g,x,cy-7*s,kw,14*s,r,EDGE);
        line(g,x+4*s,cy-7*s/2,s,ACCENT,keys[i]);
        x+=kw+6*s;
        line(g,x,cy-7*s/2,s,TEXT,desc[i]);
        x+=width(desc[i],s)+gap;
    }
}
static void paint(UINT32 *pixels,int w,int h,int tab,UINTN selected,int returned,EFI_STATUS status) {
    CANVAS g;
    layout(&g,w,h); g.px=pixels;
    ENTRY *sel=count?&entries[selected]:NULL;
    box(&g,0,0,w,h,INK);
    header(&g,tab);
    panel(&g,g.left,g.split,headings[tab]);
    help_panel(&g,tab,sel);
    if(tab==BOOT_TAB) boot_rows(&g,selected,returned,status);
    else page(&g,tab,sel);
    footer(&g,tab);
}
#endif
