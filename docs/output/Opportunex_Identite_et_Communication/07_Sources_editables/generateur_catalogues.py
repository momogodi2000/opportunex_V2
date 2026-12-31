import build_dossier as b
from pathlib import Path
from PIL import Image, ImageDraw
from copy import deepcopy
import subprocess, shutil, json, hashlib, zipfile, re, html
from reportlab.pdfgen import canvas
from reportlab.lib.colors import HexColor
from pypdf import PdfReader, PdfWriter
O=b.OUT;T=b.ROOT/'tmp/pdfs';T.mkdir(exist_ok=True)

def render(pdf,prefix,dpi=100,single=False,scale=None):
 args=['pdftoppm','-png','-r',str(dpi)]
 if single:args+=['-singlefile']
 if scale:args+=['-scale-to',str(scale)]
 subprocess.run(args+[str(pdf),str(prefix)],check=True,capture_output=True)

# Visual complement to the written charter.
p=O/'02_Charte_graphique/Planches_visuelles.pdf';c=canvas.Canvas(str(p),pagesize=(595,842))
b.box(c,0,0,595,842,b.N);b.logo(c,42,719,70);b.line(c,'Opportunex',132,746,31,'#FFFFFF','Montserrat700');b.line(c,'Trouver, vérifier et construire sa chance',42,676,15,'#FFFFFF')
b.line(c,'La palette de référence',42,603,25,'#FFFFFF','Montserrat700')
for i,(name,col) in enumerate([('Bleu nuit',b.N),('Bleu',b.B),('Orange',b.O),('Cyan',b.C),('Fond clair',b.F)]):
 x=42+i*104;b.box(c,x,465,94,94,col);c.setStrokeColor(HexColor('#C6D9EF'));c.rect(x,465,94,94,stroke=1,fill=0);b.line(c,name,x,442,9,'#FFFFFF');b.line(c,col,x,424,10,'#FFFFFF','Inter600')
b.line(c,'Montserrat',42,350,36,'#FFFFFF','Montserrat700');b.line(c,'Des titres qui indiquent la prochaine étape.',42,317,12,'#FFFFFF')
b.line(c,'Inter',42,260,30,'#FFFFFF');b.para(c,'Des textes lisibles, des raisons compréhensibles et des informations dont on connaît la source.',42,230,480,15,'#FFFFFF')
b.para(c,'Couleurs et familles : cahier des charges, p. 27. Composition de cette planche : proposition. Le pictogramme original est conservé.',42,91,500,9,'#D8E7F7');c.showPage()
b.line(c,'Hiérarchie et composants',42,779,25,b.N,'Montserrat700');b.line(c,'DÉCLINAISONS PROPOSÉES',42,748,9,b.B,'Inter600')
for i,(label,color,text) in enumerate([('Action principale',b.B,'Ouvrir la source'),('Sélection',b.O,'Accueil sélectionné'),('Surface',b.F,'Une information, une preuve')]):
 y=650-i*96;b.line(c,label,42,y+32,11,b.B,'Inter600');b.box(c,42,y-14,510,44,color);b.line(c,text,58,y+2,13,'#FFFFFF' if color==b.B else b.N,'Inter600')
b.line(c,'Alertes expliquées',42,341,20,b.N,'Montserrat700')
b.box(c,42,206,510,104,'#FFF1F0');b.line(c,'Risque élevé',58,280,14,'#B42318','Inter600');b.para(c,'Une demande de paiement est présente. Ne payez pas et recherchez l’organisme par un canal officiel.',58,259,475,11,'#902018')
b.para(c,'Les couleurs ne suffisent jamais seules. Les niveaux, motifs et actions restent écrits. Le bleu nuit sur orange assure une lecture contrastée.',42,161,510,11)
b.footer(c,2,'Planches proposées');c.showPage()
b.line(c,'Le logo respire',42,779,25,b.N,'Montserrat700');b.para(c,'Règle proposée : une marge libre égale au quart de la largeur du pictogramme.',42,740,510,12)
sz=128;x=234;y=466;b.box(c,x-32,y-32,sz+64,sz+64,b.F);c.setStrokeColor(HexColor(b.B));c.setDash(3,3);c.rect(x-32,y-32,sz+64,sz+64,stroke=1,fill=0);c.setDash();b.logo(c,x,y,sz)
b.line(c,'32 px',x-31,y-52,11,b.B);b.line(c,'128 px',x+39,y-17,11,b.B)
b.para(c,'À conserver',42,360,510,15,b.B,'Inter600');b.para(c,'Proportions, couleurs et transparence du fichier fourni. Sur un fond complexe, placer le logo dans un cartouche uni suffisamment large.',42,330,510,12)
b.para(c,'À éviter',42,250,510,15,b.B,'Inter600');b.para(c,'Étirement, recoloration, inclinaison, ombre ajoutée ou ajout d’un signe de certification. Les versions monochromes et vectorielles ne sont pas attestées par les fichiers fournis.',42,220,510,12)
b.footer(c,3,'Planches proposées');c.save()

# Individual original mockups, cropped from PDF content without redrawing it.
specs=[('01_Accueil',18,(54,137,541,377)),('02_Fiche',18,(54,443,541,707)),('03_Dons',19,(54,93,541,327)),('04_Bouclier_Android',19,(94,396,271,656)),('05_Securite_Android',19,(326,396,503,679)),('06_Carriere',20,(54,93,541,350)),('07_CV',20,(54,415,541,649)),('08_Automatisation',21,(54,93,541,355))]
r=PdfReader(O/'06_Sources/Opportunex_3_Dossier_de_conception.pdf')
for name,i,(x1,y1,x2,y2) in specs:
 page=deepcopy(r.pages[i]);H=float(page.mediabox.height);page.cropbox.lower_left=(x1,H-y2);page.cropbox.upper_right=(x2,H-y1)
 w=PdfWriter();w.add_page(page);p=O/f'03_Maquettes/References/{name}.pdf'
 with p.open('wb') as f:w.write(f)
 subprocess.run(['pdftoppm','-png','-singlefile','-cropbox','-r','160',str(p),str(p.with_suffix(''))],check=True,capture_output=True)

# Native-sized digital exports; 180 dpi for print previews.
for p in sorted((O/'04_Supports').glob('*.pdf')):
 render(p,p.with_suffix(''),dpi=180 if p.name.startswith(('05','06')) else 72,single=True)
for p in sorted((O/'01_Logo').glob('*.pdf')):render(p,p.with_suffix(''),dpi=120,single=True)

# A compact review catalogue with all ten screen concepts, desktop + mobile.
labels={'accueil':'Accueil','recherche':'Résultats de recherche','fiche':'Fiche opportunité','carriere':'Première carrière','cv':'Mon CV','dossiers':'Suivi des dossiers','bouclier':'Bouclier anti-arnaque','securite':'Centre de sécurité','automatiser':'Automatisation','soutenir':'Soutenir'}
p=O/'03_Maquettes/Catalogue_du_prototype.pdf';c=canvas.Canvas(str(p),pagesize=(842,595));c.setTitle('Catalogue des maquettes complémentaires')
for i,(key,label) in enumerate(labels.items(),1):
 b.logo(c,28,529,35);b.line(c,f'{i:02} / {label}',78,541,20,b.N,'Montserrat700');b.line(c,'PROTOTYPE COMPLÉMENTAIRE / DONNÉES FICTIVES',28,507,9,b.B)
 for prefix,x,y,w,h in [('Bureau',28,78,590,410),('Mobile',645,78,168,410)]:
  im=O/f'03_Maquettes/Prototype/{prefix}_{key}.png';a=Image.open(im);factor=min(w/a.width,h/a.height);iw=a.width*factor;ih=a.height*factor;c.drawImage(str(im),x+(w-iw)/2,y+(h-ih)/2,width=iw,height=ih)
 b.line(c,'Le prototype HTML permet de lire chaque écran à taille réelle et d’essayer les parcours simulés.',28,42,9,b.G)
 b.line(c,'Références : D3, p. 19-22. Résultats et suivi : compléments inspirés de D1, M09 et M12.',28,26,8,b.G);c.showPage()
c.save()

# Support overview for the consolidated dossier.
p=O/'04_Supports/Catalogue_des_supports.pdf';c=canvas.Canvas(str(p),pagesize=(595,842));all_supports=sorted((O/'04_Supports').glob('[0-9]*.png'))
for idx in range(0,len(all_supports),3):
 b.line(c,'Supports de communication',42,786,23,b.N,'Montserrat700');b.line(c,'CRÉATIONS PROPOSÉES / GÉNÉRATION 3 EN DÉVELOPPEMENT',42,757,8,b.B)
 for j,im in enumerate(all_supports[idx:idx+3]):
  y=520-j*213;a=Image.open(im);fac=min(200/a.width,190/a.height);iw=a.width*fac;ih=a.height*fac;c.drawImage(str(im),42+(200-iw)/2,y+(190-ih)/2,width=iw,height=ih)
  rec=next(v for v in b.support_index if v['fichier']==im.stem);b.para(c,rec['titre'],265,y+170,280,17,b.N,'Montserrat700');b.para(c,rec['texte'],265,y+105,280,10);b.line(c,f"{rec['largeur']} × {rec['hauteur']} / PDF et PNG",265,y+15,9,b.G)
 b.footer(c,idx//3+1,'Catalogue des supports');c.showPage()
c.save()

# Linked master PDF with section bookmarks.
sections=[('Analyse des six dossiers','00_Analyse/Analyse_des_six_dossiers.pdf'),('Logo de référence','01_Logo/Planche_logo_reference.pdf'),('Charte graphique','02_Charte_graphique/Charte_graphique_Opportunex.pdf'),('Planches graphiques','02_Charte_graphique/Planches_visuelles.pdf'),('Maquettes d’origine','03_Maquettes/References/Maquettes_originales_D3_pages_19_22.pdf'),('Prototype complémentaire','03_Maquettes/Catalogue_du_prototype.pdf'),('Supports de communication','04_Supports/Catalogue_des_supports.pdf'),('Kits de communication','05_Kits/Kits_de_communication.pdf')]
master=PdfWriter();starts=[];page_count=1
for title,rel in sections:
 starts.append((title,page_count));page_count+=len(PdfReader(O/rel).pages)
# Table of contents with correct offset for its own one-page cover.
index=T/'sommaire.pdf';c=canvas.Canvas(str(index),pagesize=(595,842));b.box(c,0,0,595,842,b.N);b.logo(c,42,718,72);b.line(c,'Opportunex',138,743,30,'#FFFFFF','Montserrat700')
b.para(c,'Identité visuelle et communication',42,654,500,33,'#FFFFFF','Montserrat700',40);b.para(c,'Dossier de référence et déclinaisons proposées',42,548,500,14,'#D8E7F7')
for i,(name,num) in enumerate(starts):
 y=475-i*36;b.line(c,name,42,y,11,'#FFFFFF');c.setFont('Inter600',11);c.setFillColor(HexColor(b.O));c.drawRightString(550,y,str(num+1))
b.para(c,'Lecture des six documents fournis : 117 pages. Logo et maquettes existants conservés. Charte détaillée et nouveaux supports à adopter par ETS Monthe Network.',42,137,500,10,'#D8E7F7');b.line(c,'SOURCE : DOSSIERS DU 29 DÉCEMBRE 2026 / LIVRAISON V1.0',42,63,8,'#D8E7F7');c.save()
master.append(str(index))
for title,rel in sections:master.append(str(O/rel),outline_item=title)
with (O/'Opportunex_Dossier_identite_et_communication.pdf').open('wb') as f:master.write(f)

# Local gallery and entry point.
def link(rel,label):return f'<a href="{rel}">{label}</a>'
gallery=[]
for im in all_supports:gallery.append(f'<article><a href="04_Supports/{im.stem}.pdf"><img src="04_Supports/{im.name}" alt="{html.escape(im.stem)}"></a><p>{html.escape(im.stem.replace("_"," "))}</p>{link("04_Supports/"+im.stem+".pdf","PDF")} · {link("04_Supports/"+im.name,"PNG")}</article>')
entry='''<!doctype html><html lang="fr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Opportunex - dossier de communication</title><style>@font-face{font-family:Inter;src:url('02_Charte_graphique/Polices/Inter-400.ttf')}@font-face{font-family:Montserrat;src:url('02_Charte_graphique/Polices/Montserrat-700.ttf')}*{box-sizing:border-box}body{margin:0;color:#052651;background:#F2F6FB;font:16px/1.6 Inter,Arial}header{padding:60px max(6vw,24px);background:#052651;color:white}header img{width:80px}h1,h2,h3{font-family:Montserrat;line-height:1.2}h1{font-size:clamp(32px,5vw,64px);max-width:1000px}header p{max-width:760px;color:#D8E7F7}.button{display:inline-block;background:#F89E14;color:#052651;padding:14px 22px;text-decoration:none;margin:12px 12px 0 0;border-radius:8px}main{padding:40px max(6vw,24px);max-width:1600px;margin:auto}.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(260px,1fr));gap:22px}article{background:white;border:1px solid #DDE5EF;border-radius:12px;padding:24px}article img{width:100%;height:330px;object-fit:contain;background:#F2F6FB}a{color:#07478E}section{margin:36px 0 60px}.note{padding:20px;border-left:4px solid #F89E14;background:white}li{margin:8px 0}.swatches{display:flex;flex-wrap:wrap;gap:16px}.swatches div{padding:20px;min-width:150px;border:1px solid #DDE5EF}footer{padding:30px 6vw;background:#052651;color:white}</style></head><body><header><img src="01_Logo/Opportunex_logo_reference_400px.png" alt="Logo Opportunex"><p>ETS MONTHE NETWORK / DOSSIER V1.0</p><h1>Trouver, vérifier et construire sa chance.</h1><p>Identité visuelle, maquettes et communication réunies à partir des six dossiers du projet. Références conservées et créations complémentaires clairement identifiées.</p><a class="button" href="Opportunex_Dossier_identite_et_communication.pdf">Lire le dossier complet</a><a class="button" href="03_Maquettes/Prototype/index.html">Explorer le prototype</a></header><main><div class="note"><b>Statut des éléments.</b> Le logo est extrait des PDF ; couleurs et polices sont documentées. Les règles complémentaires de la charte et les nouveaux supports sont proposés pour adoption par ETS Monthe Network. La génération 3 est présentée en développement.</div><section><h2>Les éléments du dossier</h2><div class="grid">'''
for title,rel in sections:entry+=f'<article><h3>{title}</h3>{link(rel,"Ouvrir le PDF")}</article>'
entry+='</div></section><section><h2>Palette de référence</h2><div class="swatches">'
for col in [b.N,b.B,b.O,b.C,b.F]:entry+=f'<div style="background:{col};color:{"white" if col in [b.N,b.B] else b.N}">{col}</div>'
entry+='</div><p>Montserrat pour les titres, Inter pour le texte. Source : cahier des charges, p. 27.</p></section><section><h2>Supports prêts à consulter</h2><div class="grid">'+''.join(gallery)+'</div></section><section><h2>Kits et fichiers réutilisables</h2><ul>'
for p in sorted((O/'05_Kits').glob('*')):
 entry+='<li>'+link('05_Kits/'+p.name,p.stem.replace('_',' '))+'</li>'
entry+='</ul><p>'+link('01_Logo/Opportunex_logo_reference_400px.png','Logo PNG original')+' · '+link('02_Charte_graphique/design-tokens.json','Couleurs et paramètres JSON')+' · '+link('03_Maquettes/LIRE_MOI.md','Guide des maquettes')+'</p></section><section><h2>Mode d’emploi</h2><ol><li>Ouvrir le dossier PDF pour une lecture complète.</li><li>Utiliser le prototype local pour présenter les parcours fictifs.</li><li>Choisir un visuel PDF ou PNG et son texte dans les kits.</li><li>Adapter les coordonnées et confirmer le statut produit avant diffusion.</li></ol><p>Les six PDF d’origine sont conservés dans 06_Sources. Aucun fichier applicatif du projet n’a été modifié.</p></section></main><footer>Opportunex / ETS Monthe Network · Identité de référence et déclinaisons proposées</footer></body></html>'
(O/'OUVRIR_LE_DOSSIER.html').write_text(entry,encoding='utf-8')
(O/'LIRE_MOI.txt').write_text('''OPPORTUNEX - IDENTITÉ VISUELLE ET COMMUNICATION

Commencer par OUVRIR_LE_DOSSIER.html ou Opportunex_Dossier_identite_et_communication.pdf.

00_Analyse : synthèse sourcée des six documents (117 pages).
01_Logo : logo PNG 400 x 400 extrait sans retouche, planche PDF et signatures proposées.
02_Charte_graphique : charte, planches visuelles, couleurs CSS/JSON, polices et licences.
03_Maquettes : 8 références originales, prototype HTML de 10 vues, captures bureau/mobile et catalogue.
04_Supports : 9 visuels en PDF/PNG (réseaux, story, bannière, affiche, flyer et carrousel).
05_Kits : réseaux sociaux, communauté, presse, partenaires, atelier, présentation et diffusion ; calendrier CSV et signature HTML.
06_Sources : six PDF originaux conservés.
07_Sources_editables : textes et génération des déclinaisons.

Les références existantes et les créations proposées sont distinguées. La charte détaillée n'est pas une charte signée retrouvée : ETS Monthe Network doit l'adopter pour lui donner un statut officiel. L'original vectoriel du logo n'a pas été fourni. Aucun lancement, envoi de message, paiement ou publication n'a été effectué.

Le prototype se consulte hors ligne. Les liens vers le portail sont les seuls liens publics proposés. Les scripts sont des sources de mise en page, pas une nouvelle application Opportunex.
''',encoding='utf-8')

# Editable materials and authoring sources, with the exact originals needed to regenerate.
for folder in ['00_Analyse','02_Charte_graphique','05_Kits']:
 for p in (O/folder).glob('*.md'):shutil.copy2(p,O/'07_Sources_editables'/p.name)
shutil.copy2(T/'build_dossier.py',O/'07_Sources_editables/generateur_documents.py')
shutil.copy2(T/'finish_dossier.py',O/'07_Sources_editables/generateur_catalogues.py')
shutil.copy2(T/'render_prototype.cjs',O/'07_Sources_editables/captures_prototype.cjs')
(O/'07_Sources_editables/LIRE_MOI.md').write_text('''# Modifier les livrables

Pour les textes : éditer les fichiers Markdown et supports.json. Pour les maquettes : éditer ../03_Maquettes/Prototype/index.html (HTML/CSS/JavaScript autonome). Pour les couleurs : modifier les tokens CSS/JSON en cohérence avec la charte. Les PDF contiennent des formes et textes vectoriels, plus le logo matriciel d'origine.

Les scripts Python livrés documentent la fabrication et les coordonnées de mise en page. Ils sont fournis comme sources techniques ; ils ne sont pas un installateur portable. Le générateur initial a été exécuté depuis E:/IT Project/opportunex/tmp/pdfs avec Python 3.12, reportlab, pypdf, Pillow et fontTools. Les entrées étaient les PDF de docs/, le logo extrait tmp/pdfs/X4.png, les fichiers variables Montserrat.ttf et Inter.ttf de tmp/authoring, puis le prototype HTML. Le script de catalogues importe build_dossier, utilise Poppler pdftoppm et les captures préalables de Chromium. Adapter les chemins et les noms des modules avant réutilisation ailleurs.

La version HTML du prototype et les polices statiques incluses sont directement réutilisables, sans ces dépendances. Les PDF, PNG, Markdown et CSV sont les livrables finaux. Les fichiers ne contiennent ni secret ni identifiant de service.

Polices : https://github.com/google/fonts/tree/main/ofl/montserrat et https://github.com/google/fonts/tree/main/ofl/inter ; licences OFL jointes dans 02_Charte_graphique/Polices.
''',encoding='utf-8')

# Render every newly authored editorial PDF for review. No source PDFs duplicated in QA.
review=T/'review';review.mkdir(exist_ok=True)
to_review=[O/'00_Analyse/Analyse_des_six_dossiers.pdf',O/'02_Charte_graphique/Charte_graphique_Opportunex.pdf',O/'02_Charte_graphique/Planches_visuelles.pdf',O/'05_Kits/Kits_de_communication.pdf',O/'04_Supports/Catalogue_des_supports.pdf']
for p in to_review:render(p,review/p.stem,dpi=95)
imgs=sorted(review.glob('*.png'))
for start in range(0,len(imgs),6):
 sheet=Image.new('RGB',(1110,1100),'#d9e2ec');dr=ImageDraw.Draw(sheet)
 for j,p in enumerate(imgs[start:start+6]):
  a=Image.open(p).convert('RGB');a.thumbnail((355,510));x=(j%3)*370+(355-a.width)//2;y=(j//3)*550;sheet.paste(a,(x,y));dr.text(((j%3)*370+5,y+515),p.stem[:46],fill='black')
 sheet.save(T/f'controle_documents_{start//6+1}.jpg')
print('Final catalogues, master PDF and gallery built.',flush=True)
