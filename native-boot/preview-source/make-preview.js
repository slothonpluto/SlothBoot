const fs=require("fs"),{execFileSync}=require('child_process');
const shots={};
for(const [res,w,h] of [['w',1280,800],['n',800,600]]) {
  for(let tab=0;tab<5;tab++) for(const i of (tab===1||tab===2?[0,1,2,3,4,5,'e']:[0,'e'])){
    let ppm=execFileSync('native-boot/out/preview',[w,h,tab,i==='e'?0:i,i==='e'?0:6],{maxBuffer:4000000});
    let png=execFileSync('convert',['ppm:-','-strip','-define','png:exclude-chunk=time','png:-'],{input:ppm});
    if(tab===1&&i===1&&res==='w')fs.writeFileSync('native-boot/preview/SlothBoot-Green.png',png);
    shots[[res,tab,i].join('-')]=png.toString('base64');
  }
}
const html=fs.readFileSync('native-boot/preview-source/offline.html','utf8').replace('__SCREENS__',JSON.stringify(shots)).replace('__FALLBACK__',shots['w-1-1']);
fs.writeFileSync('native-boot/preview/SlothBoot-Preview.html',html);
console.log(Object.keys(shots).length,'menu previews created.');
