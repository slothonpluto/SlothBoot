// Exercise the preview as a standalone state machine, without browser or network access.
const fs=require('node:fs'),vm=require('node:vm'),assert=require('node:assert/strict');
const src=fs.readFileSync(process.argv[2]||'native-boot/preview/SlothBoot-Preview.html','utf-8').split('<script>')[1].split('</script>')[0];
const screens=JSON.parse(src.split('const shots=')[1].split(';\n')[0]);
assert.equal(Object.keys(screens).length,40);
function checkImage(uri,w,h) {
  assert(uri.startsWith('data:image/png;base64,'));
  const b=Buffer.from(uri.split(',')[1],'base64');
  assert.equal(b.subarray(1,4).toString(),'PNG');
  assert.equal(b.readUInt32BE(16),w);assert.equal(b.readUInt32BE(20),h);
}
for(const [key,bytes] of Object.entries(screens))checkImage('data:image/png;base64,'+bytes,...(key[0]==='n'?[800,600]:[1280,800]));
for(const narrow of [false,true]){
 const make=()=>({style:{},items:[],hidden:true,focus(){},replaceChildren(){this.items=[]},appendChild(el){this.items.push(el)},setAttribute(k,v){this[k]=v}});
 const nodes={},node=id=>nodes[id]??(nodes[id]=make());
 const phone={matches:narrow,addEventListener(event,fn){this.run=fn}};
 const uk={key:'',target:{matches:()=>false},preventDefault(){}};
 const keys=['ArrowLeft','ArrowRight','ArrowUp','ArrowDown','Enter','r','Escape'].map(key=>({dataset:{key}}));
 const document={getElementById:node,createElement:make,querySelectorAll:()=>keys};
 const window={addEventListener(evt,fn){this.run=fn}};
 vm.runInNewContext(src,{window,document,matchMedia:()=>phone});
 const key=k=>window.run({...uk,key:k});
 const click=name=>{const b=node('targets').items.find(b=>b['aria-label']===name);assert(b,name);b.onclick()};
 const status=msg=>{assert(node('display').alt.includes(msg),msg);checkImage(node('display').src,...(phone.matches?[800,600]:[1280,800]))};
 status('Zorin'); click('Debian');status('Debian');click('Details');status('Details');key('Enter');status('Boot');
 keys[4].onclick();assert.equal(node('msg').textContent,'Debian');assert(!node('notice').hidden);
 key('Escape');assert(node('notice').hidden);key('ArrowUp');status('Fedora');
 key('r');status('Windows');key('ArrowUp');status('Removable');key('ArrowDown');status('Windows');
 for (const tab of ['Main','Boot','Details','Help','Exit']){click(tab);status(tab)}
 key('Enter');assert(!node('notice').hidden);node('back').onclick();assert(node('notice').hidden);
 node('toggle').onclick();status('No loaders');key('Enter');assert(node('notice').hidden);
 for (const tab of ['Main','Boot','Details','Help','Exit']){click(tab);status(tab)}
 node('toggle').onclick();status('Windows');
 phone.matches=!phone.matches;phone.run();status('Windows');click('Boot');
 for(const b of node('targets').items){
  for(const prop of ['top','left','width','height'])assert(parseFloat(b.style[prop])>=0&&parseFloat(b.style[prop])<=100);
  assert(parseFloat(b.style.left)+parseFloat(b.style.width)<=100);
  assert(parseFloat(b.style.top)+parseFloat(b.style.height)<=100);
 }
 console.log('PASS',narrow?'phone':'desktop','preview controls, placeholders, dialogs, mode change and target bounds');
}
