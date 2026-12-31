const {chromium}=require('playwright-core');
const fs=require('node:fs');
const path=require('node:path');
process.chdir(path.resolve(__dirname, '..'));
const assert=require('node:assert/strict');
(async()=>{
 const browser=await chromium.launch({channel:'chrome',headless:true});
 try{
 for(const lang of ['en-US','pt-BR']){
 const page=await browser.newPage({locale:lang});
 page.setDefaultTimeout(15000);
 const errors=[];
 page.on('pageerror',e=>errors.push(e.message));
 await page.addInitScript(()=>{window.commands=[];window.KubaNative={send:p=>commands.push(JSON.parse(p))}});
 await page.route('http://localhost/**',async route=>{
 let file=new URL(route.request().url()).pathname.slice(1);
 if(file.endsWith('/'))file+='index.html';
 file='docs/'+file;
 if(!path.resolve(file).startsWith(path.resolve('docs')+path.sep) || !fs.existsSync(file))return route.fulfill({status:404});
 await route.fulfill({path:file,contentType:file.endsWith('.mjs')?'text/javascript':undefined});
 });
 const targets = process.env.KUBA_TEST_SITE === '1' ? ['controles/', 'android/cuba_v4/'] : ['android/cuba_v4/'];
 for(const url of targets){
 await page.goto(url.startsWith('android')?require('url').pathToFileURL(path.resolve('Kuba-Control-Android/app/build/intermediates/assets/debug/mergeDebugAssets/cuba_v4/index.html')).href:'http://localhost/'+url);
 if(url.startsWith('android')){
 assert.equal(await page.evaluate(()=>{const tag=document.createElement('script');tag.textContent='window.untrusted=true';document.head.appendChild(tag);return !!window.untrusted}),false);
 assert(await page.evaluate(()=>Array.from(document.images).every(i=>i.naturalWidth>0)));
 }
 console.log(url,lang,errors,await page.title());
 assert.deepEqual(errors,[]);
 assert.equal(await page.locator('#connect').innerText(),lang==='en-US'?'Connect':'Conectar');
 assert.equal(await page.locator('[data-mode]').count(),3);
 assert.equal(await page.locator('.gain-row').count(),2);
 assert.equal(await page.locator('.gain-row input').first().getAttribute('aria-label'),lang==='en-US'?'ANC gain in decibels':'Ganho ANC em decibéis');
 if(url.startsWith('android')){
 const checkPhoto = async phase => {
   const photo = page.locator('#hero');
   assert.equal(await photo.getAttribute('src'), 'assets/mali2-' + phase + '.png');
   await photo.evaluate(img => img.decode());
   const box = await photo.boundingBox();
   assert(Math.abs(box.width - box.height) < 1);
 };
 await checkPhoto('closed');
 await page.click('#connect');
 await page.evaluate(()=>window.kubaUpdate({connected:true,controlsReady:false,busy:false}));
 await checkPhoto('open');
 await page.evaluate(()=>window.kubaUpdate({busy:true}));
 await checkPhoto('reading');
 await page.evaluate(()=>window.kubaUpdate({busy:false}));
 await page.evaluate(()=>window.kubaUpdate({connected:true,controlsReady:true,gains:{anc:-18,trans:-6},battery:72,mode:'anc'}));
 await checkPhoto('connected');
 await page.click('[data-mode=transparencia]');
 await page.click('[data-tab=trans]');
 await page.click('[data-limit="-30"]');
 await page.click('#apply');
 await page.click('[data-limit="0"]');
 await page.click('#apply');
 await page.click('#remember-settings');
 await page.click('[data-tab=device]');
 await page.click('[data-command="exportar-anc"]');
 let sent=await page.evaluate(()=>commands);

 assert.deepEqual(sent[2],{action:'apply',value:{trans:-30}});
 assert.deepEqual(sent[3],{action:'apply',value:{trans:0}});
 await page.evaluate(()=>window.kubaUpdate({connected:false,controlsReady:false}));
 await checkPhoto('closed');
 assert(await page.isDisabled('#apply'));
 await page.evaluate(()=>window.kubaUpdate({connected:true,controlsReady:true,gains:{anc:-16,trans:-9},battery:42,mode:'normal'}));
 assert.equal(await page.inputValue('#trans'),lang==='en-US'?'-9.00':'-9,00');
 assert(await page.isDisabled('#apply'));
 for(const selector of ['[data-command=prev]','[data-command=toggle]','[data-command=next]','[data-command=volume-down]','[data-command=volume-up]','[data-command=ganhos]','[data-command=info]','#reset','#restore-all']){
 await page.click(`[data-tab=${selector==='#reset'?'anc':'device'}]`);
 await page.click(selector);
 }
 await page.click('#connect');
 assert.equal(await page.evaluate(()=>commands.pop().action),'disconnect');
 assert.deepEqual(await page.evaluate(()=>commands.slice(-9).map(c=>c.action)),['prev','toggle','next','volume-down','volume-up','ganhos','info','reset','restore']);
 } else {
 await page.click('#connect');
 assert(await page.isVisible('#risk'));
 await page.click('#risk [value=cancel]');
 assert(await page.isDisabled('#apply'));
 }
 for(const width of [320,360,390,700,1100]){
 await page.setViewportSize({width,height:850});
 assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth),width);console.log(width,await page.evaluate(()=>[document.documentElement.scrollWidth,...Array.from(document.querySelectorAll('button,[data-text]')).filter(el=>el.scrollWidth>el.clientWidth+2 && el.clientWidth).map(el=>el.innerText)]));
 }
 assert.deepEqual(errors,[]);
 }
 await page.close();
 }
 } finally {await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1})
