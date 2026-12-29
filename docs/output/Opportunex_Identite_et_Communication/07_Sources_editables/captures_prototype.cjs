const {chromium}=require('C:/Program Files/WindowsApps/OpenAI.CodexPrimaryRuntime.v26-1221-1159-0_26.1221.1159.0_x64__3k8sg7r9htsxt/dependencies/node/node_modules/playwright');
const fs=require('fs'),path=require('path');
(async()=>{
 const root=path.resolve('output/Opportunex_Identite_et_Communication'),dest=path.join(root,'03_Maquettes/Prototype');
 const browser=await chromium.launch({executablePath:'C:/Program Files/Google/Chrome/Application/chrome.exe',headless:true,args:['--allow-file-access-from-files']});
 const page=await browser.newPage({viewport:{width:1440,height:1050},deviceScaleFactor:1});const errors=[];page.on('pageerror',e=>errors.push(e.message));
 const base='file:///'+path.join(dest,'index.html').replaceAll('\\','/');
 await page.goto(base);await page.evaluate(()=>document.fonts.ready);
 const ids=['accueil','recherche','fiche','carriere','cv','dossiers','bouclier','securite','automatiser','soutenir'];
 for(const id of ids){await page.evaluate(id=>{show(id);msg('Démonstration : les données sont fictives et les actions sont simulées.');},id);await page.screenshot({path:path.join(dest,`Bureau_${id}.png`),fullPage:true});}
 await page.evaluate(()=>show('fiche'));await page.getByRole('button',{name:'Suivre cette opportunité',exact:true}).click();
 if(!await page.locator('main').innerText().then(t=>t.includes('Technicien réseau')))throw Error('Suivi failed');
 await page.evaluate(()=>show('automatiser'));await page.getByRole('button',{name:'Faire un essai sans envoi',exact:true}).click();
 if(!await page.locator('#status').innerText().then(t=>t.includes('bloqué')))throw Error('Simulation failed');
 await page.getByRole('button',{name:'Tout arrêter',exact:true}).click();
 const widths=[];await page.setViewportSize({width:390,height:844});
 for(const id of ids){await page.evaluate(id=>{show(id);msg('Démonstration : les données sont fictives et les actions sont simulées.');},id);await page.screenshot({path:path.join(dest,`Mobile_${id}.png`),fullPage:true});widths.push([id,await page.evaluate(()=>document.documentElement.scrollWidth)]);}
 await browser.close();
 fs.writeFileSync('tmp/pdfs/prototype_checks.json',JSON.stringify({errors,widths,checks:['10 vues bureau','10 vues mobile','Suivi fictif','Simulation bloquée','Arrêt'],browser:'Chromium via Google Chrome headless'},null,2));
 if(errors.length||widths.some(x=>x[1]>390))throw Error(JSON.stringify({errors,widths}));
 console.log('Prototype: 20 captures, actions vérifiées, aucune erreur JS, aucun débordement à 390 px.');
})().catch(e=>{console.error(e);process.exit(1)});
