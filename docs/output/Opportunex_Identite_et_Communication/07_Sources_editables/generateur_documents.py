from pathlib import Path
import sys, json, shutil, hashlib, base64, html, csv, zipfile
ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'tmp/authoring'))
from fontTools.ttLib import TTFont as FTFont
from fontTools.varLib.instancer import instantiateVariableFont
from reportlab.pdfgen import canvas
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.lib.colors import HexColor, Color, white
from reportlab.platypus import Paragraph
from reportlab.lib.styles import ParagraphStyle
from reportlab.lib.utils import ImageReader
from pypdf import PdfReader, PdfWriter

OUT=ROOT/'output/Opportunex_Identite_et_Communication'
DIRS=['00_Analyse','01_Logo','02_Charte_graphique/Polices','03_Maquettes/References','03_Maquettes/Prototype','04_Supports','05_Kits','06_Sources','07_Sources_editables']
for d in DIRS: (OUT/d).mkdir(parents=True,exist_ok=True)
N='#052651'; B='#07478E'; O='#F89E14'; C='#12B5EA'; F='#F2F6FB'; G='#52657C'
LOGO=OUT/'01_Logo/Opportunex_logo_reference_400px.png'
shutil.copy2(ROOT/'tmp/pdfs/X4.png',LOGO)
for family,weights in [('Montserrat',[600,700]),('Inter',[400,600])]:
 for weight in weights:
  src=ROOT/f'tmp/authoring/{family}.ttf'
  dest=OUT/f'02_Charte_graphique/Polices/{family}-{weight}.ttf'
  font=FTFont(src); axes={'wght':weight}
  if family=='Inter': axes['opsz']=14
  instantiateVariableFont(font,axes,inplace=True).save(dest)
  pdfmetrics.registerFont(TTFont(f'{family}{weight}',str(dest)))
 shutil.copy2(ROOT/f'tmp/authoring/{family}-OFL.txt',OUT/f'02_Charte_graphique/Polices/{family}-OFL.txt')
pdfmetrics.registerFontFamily('Inter400',normal='Inter400',bold='Inter600',italic='Inter400',boldItalic='Inter600')

def para(c,text,x,y,width,size=10.5,color=N,font='Inter400',leading=None):
 st=ParagraphStyle('p',fontName=font,fontSize=size,leading=leading or size*1.48,textColor=HexColor(color),spaceAfter=0)
 p=Paragraph(text,st); w,h=p.wrap(width,2000); p.drawOn(c,x,y-h); return y-h
def line(c,text,x,y,size=10,color=N,font='Inter400'):
 c.setFillColor(HexColor(color));c.setFont(font,size);c.drawString(x,y,text)
def box(c,x,y,w,h,color):
 c.setFillColor(HexColor(color));c.rect(x,y,w,h,fill=1,stroke=0)
def logo(c,x,y,size=42):c.drawImage(str(LOGO),x,y,width=size,height=size,mask='auto')
def footer(c,page,label,w=595,h=842):
 line(c,'OPPORTUNEX  /  ETS MONTHE NETWORK',42,27,7,G)
 c.setFont('Inter400',7);c.setFillColor(HexColor(G));c.drawRightString(w-42,27,f'{label}  /  {page:02}')
def doc(path,title,subtitle,pages):
 p=OUT/path;c=canvas.Canvas(str(p),pagesize=(595,842));c.setTitle(title);c.setAuthor('ETS Monthe Network - dossier préparé avec assistance IA')
 box(c,0,0,595,842,N);logo(c,44,702,76);line(c,'OPPORTUNEX',140,735,22,'#FFFFFF','Montserrat700')
 line(c,'TROUVER, VÉRIFIER ET CONSTRUIRE SA CHANCE',44,661,10,'#FFFFFF')
 box(c,44,609,60,5,O);para(c,title,44,570,500,36,'#FFFFFF','Montserrat700',43)
 para(c,subtitle,44,395,470,15,'#D8E7F7')
 line(c,'Références du projet : version 3.0, 29 décembre 2026',44,116,10,'#FFFFFF')
 para(c,'Éléments existants conservés. Compléments éditoriaux et graphiques proposés pour adoption par ETS Monthe Network.',44,86,480,9,'#D8E7F7')
 c.showPage()
 md=['# '+title,subtitle,'']
 for i,(heading,blocks) in enumerate(pages,2):
  logo(c,42,779,26);line(c,'OPPORTUNEX / DOSSIER DE COMMUNICATION',80,790,8,B)
  y=para(c,heading,42,748,510,23,N,'Montserrat700',29)-20
  box(c,42,y,46,3,O);y-=20;md+=['## '+heading,'']
  for sub,txt in blocks:
   if sub:y=para(c,sub,42,y,510,12,B,'Inter600')-7;md+=['### '+sub]
   y=para(c,txt,42,y,510,10.3,N)-17;md+=[txt.replace('<br/>','\n').replace('<b>','').replace('</b>',''),'']
  if y<58:raise ValueError(f'Page overflow {path} {heading} y={y}')
  footer(c,i,title[:34]);c.showPage()
 c.save();p.with_suffix('.md').write_text('\n'.join(md),encoding='utf-8');return p

analysis_pages=[
('Les six dossiers, une même promesse',[
 ('Périmètre de lecture','Les six PDF ont été analysés, soit 117 pages : cahier des charges (40), analyse (16), conception (23), réalisation (14), déploiement (12) et rapport du projet (12). Les résultats techniques ci-dessous sont rapportés par les documents ; les tests du logiciel n’ont pas été rejoués dans cette mission.'),
 ('Positionnement','Opportunex aide à trouver des opportunités publiques, à comprendre leur correspondance avec un profil, à repérer des indices d’arnaque et à préparer une candidature. Le début de carrière est central : compétences, projets, preuves et CV. La sécurité est un service compréhensible pour la personne, pas une promesse d’infaillibilité. [D1, p. 3-7 ; D2, p. 5-7]'),
 ('Publics','Débutants, étudiants, personnes sans diplôme ou sans CV, indépendants, associations, petites entreprises et accompagnateurs. Les supports doivent employer un français simple et rester lisibles sur téléphone et avec une connexion limitée. [D1, p. 6, 18, 24]'),
 ('Identité retrouvée','Le même pictogramme apparaît sur les six couvertures. Le fichier PNG de 400 × 400 pixels est extrait du D1, p. 1, sans retouche. La palette et les familles Montserrat / Inter sont explicitement définies dans D1, p. 27. La signature « Trouver, vérifier et construire sa chance » figure sur les couvertures.')]),
('Ce que chaque dossier apporte',[
 ('D1 - Cahier des charges','Cadre fonctionnel : 32 modules, 309 exigences, publics, périmètre et valeurs. La p. 27 fournit les cinq couleurs et les polices ; la p. 33 réserve les règles d’usage du nom et du logo à ETS Monthe Network. Budget et calendrier restent prévisionnels. [p. 3, 6-8, 27-34]'),
 ('D2 - Dossier d’analyse','Règles de langage : une information absente reste « Non précisé » ; source, correspondance, éligibilité et risque ne se confondent pas. L’autonomie requiert un mandat ; les avantages d’un don ne conditionnent pas les fonctions. Ces règles guident le prototype et les messages. [p. 5-7, 15-16]'),
 ('D3 - Dossier de conception','Huit maquettes : accueil, fiche, dons, bouclier Android, sécurité Android, carrière, CV et automatisation. Elles sont reproduites à l’identique dans le dossier References. Les zones tactiles de 48 dp, les alertes expliquées et l’arrêt visible deviennent des règles de design. [p. 19-22]'),
 ('D4 - Dossier de réalisation','Le moteur et les dons sont testés sous Linux ; l’interface complète, la collecte et les paquets restent à produire. Les 43 tests annoncés et les dons simulés ne constituent pas une recette publique. Le bouclier atteint 85 % sur un petit corpus synthétique, sous ses objectifs. [p. 3, 9-14]'),
 ('D5 et D6 - Déploiement et rapport','Les procédures sont préparées, les fiches terrain ne sont pas remplies. La clôture n’est pas acquise. Les textes de communication décrivent donc un projet en développement et renvoient vers le portail de référence. [D5, p. 3, 6, 11-12 ; D6, p. 3-6, 12]')]),
('État réel et formulations à employer',[
 ('Version 2.1 / génération 3','Les dossiers indiquent une version 2.1.0 Windows déjà distribuée à leur date. Ils décrivent la génération 3 comme en développement : ne pas annoncer une sortie Windows, Linux ou Android de la version 3. Le présent dossier ne certifie pas la disponibilité actuelle sur le portail. [D4, p. 3 ; D5, p. 3]'),
 ('Preuves utilisables','« Un moteur Rust, une première orientation et un export CV Word sont décrits et testés sous Linux dans les dossiers. » Éviter « plateforme terminée » et « fonctionne déjà sur tous les téléphones ». [D4, p. 3, 10, 13-14]'),
 ('Promesses à exclure','Aucun emploi, financement, entretien, résultat d’orientation ou taux de sécurité garanti. « Aucun signal détecté » ne signifie pas « annonce sûre ». Les scores ne sont pas des probabilités d’admission. [D1, p. 7 ; D3, p. 9-12 ; D6, p. 7]'),
 ('Points à aligner avant une campagne de sortie','La licence de la génération 3 et la politique de dons doivent être confirmées par l’éditeur. Les dossiers signalent un écart avec la présentation de la 2.1. Ne pas diffuser un appel au paiement réel à partir des supports de ce dossier. [D1, p. 33-34 ; D5, p. 6-8]'),
 ('Cohérence des écrans','Le cahier inclut la date limite parmi les critères du score (EF-08.01, p. 11), alors que D3, p. 9 la traite comme blocage et tri. Le prototype suit D3 et distingue score, éligibilité et risque. Les montants de dons restent libellés FCFA dans les maquettes de référence ; la devise du paiement réel reste à confirmer. [D3, p. 14]')]),
('Statut et traçabilité des livrables',[
 ('Référence existante','01_Logo contient le logo des PDF, et 03_Maquettes/References les huit maquettes publiées dans D3. Ces éléments attestent l’identité employée dans les dossiers ; ils ne prouvent pas un dépôt de marque ni une approbation juridique.'),
 ('Charte formalisée','02_Charte_graphique reprend strictement les couleurs et polices documentées. Les tailles minimales, espacements, contrastes, gabarits, variantes de signature et règles de composition sont des compléments proposés. La charte devient officielle après adoption par ETS Monthe Network ; aucune signature n’a été inventée.'),
 ('Créations complémentaires','Le prototype navigable, les affiches, publications sociales et kits sont de nouvelles déclinaisons. Ils portent le contexte « version 3 en développement » ou « prototype ». Les annonces, personnes et indicateurs des écrans sont fictifs. Aucun service externe, candidature ou paiement n’est exécuté.'),
 ('Sources conservées','D1 à D6 désignent les fichiers originaux copiés dans 06_Sources. Les numéros cités correspondent aux pages PDF, couvertures incluses. Le manifeste SHA-256 permet de contrôler l’identité des fichiers livrés. Les polices viennent du dépôt Google Fonts et sont accompagnées de leur licence OFL.'),
 ('Adoption de la charte','Autorité prévue : ETS Monthe Network, avec ING Momo Godi Yvan. Décision : à renseigner. Date : à renseigner. Version adoptée : à renseigner. Cette formalité porte sur les nouvelles règles ; elle ne bloque pas la consultation et la révision des fichiers livrés.')])]
doc('00_Analyse/Analyse_des_six_dossiers.pdf','Analyse des six dossiers','Fondements de la marque, état du produit et traçabilité des livrables.',analysis_pages)

def luminance(h):
 a=[int(h[i:i+2],16)/255 for i in (1,3,5)];a=[v/12.92 if v<=.04045 else ((v+.055)/1.055)**2.4 for v in a];return .2126*a[0]+.7152*a[1]+.0722*a[2]
def ratio(a,b):
 x,y=sorted([luminance(a),luminance(b)]);return (y+.05)/(x+.05)
contrasts=' ; '.join(f'{a} sur {b} : {ratio(a,b):.2f}:1' for a,b in [(N,'#FFFFFF'),('#FFFFFF',B),(N,O),(N,C),('#FFFFFF',O),('#FFFFFF',C)])
charte=[
('Une identité fidèle aux dossiers',[
 ('Nom et signature','Écrire Opportunex, avec une majuscule initiale. Signature de référence : « Trouver, vérifier et construire sa chance ». L’éditeur est ETS Monthe Network. Le porteur indiqué dans les dossiers est ING Momo Godi Yvan. [D1, p. 1]'),
 ('Personnalité','Accessible, précise, encourageante et honnête sur ses limites. Parler d’une prochaine action concrète : chercher une source, comparer les critères, préparer une pièce ou montrer une preuve. Éviter le vocabulaire de gain garanti, la pression et les fausses urgences.'),
 ('Périmètre officiel / proposé','Les couleurs et familles typographiques viennent de D1, p. 27. Le logo est celui des couvertures. Les règles détaillées de cette charte sont une formalisation proposée pour adoption ; elles ne sont pas présentées comme une charte signée retrouvée dans les six PDF.'),
 ('Territoire visuel','Fond bleu nuit, titres structurés, larges surfaces claires et accent orange ponctuel. Le cyan sert de détail ou de repère technique. Les photos ne sont pas nécessaires pour comprendre le message : privilégier le texte, les interfaces et les preuves lisibles.')]),
('Logo et signatures',[
 ('Fichier maître disponible','PNG RGBA 400 × 400 pixels, extrait directement de la couverture du cahier des charges. Le globe, la loupe, la flèche et les barres forment un seul pictogramme à conserver. Aucun original vectoriel n’a été trouvé dans le dépôt inspecté ou fourni séparément.'),
 ('Déclinaisons livrées','Pictogramme original, planche PDF de référence, signature horizontale sur fond clair et sur fond bleu nuit. Ces signatures associent le pictogramme intact au nom en Montserrat : ce sont des compositions proposées, pas un nouveau dessin du logo. Ne pas appeler un PNG placé dans un PDF un logo vectoriel.'),
 ('Zone de protection proposée','Préserver autour du pictogramme une marge d’au moins un quart de sa largeur. Pour une icône de 64 px : 16 px de marge extérieure. Dans la signature horizontale, garder un écart de 0,25 fois la largeur de l’icône entre le pictogramme et le nom.'),
 ('Tailles et impression','Minimum conseillé : pictogramme 32 px sur écran, 12 mm sur papier. À 300 ppp, le fichier maître permet environ 33,9 mm de côté sans agrandissement. Pour une enseigne ou une grande icône imprimée, demander le fichier vectoriel ou le maître haute définition à l’éditeur.'),
 ('À proscrire','Étirer, incliner, recolorer, redessiner, retirer la flèche, ajouter une ombre ou fusionner le pictogramme avec un logo partenaire. Aucune variante monochrome officielle n’est fournie. Utiliser un cartouche clair ou le fichier original si le fond gêne la lecture.')]),
('Palette de référence',[
 ('Couleurs documentées [D1, p. 27]','Bleu nuit <b>#052651</b> - RGB 5, 38, 81 : menu, titres et fonds de marque.<br/>Bleu <b>#07478E</b> - RGB 7, 71, 142 : actions et liens.<br/>Orange <b>#F89E14</b> - RGB 248, 158, 20 : accent et sélection.<br/>Cyan <b>#12B5EA</b> - RGB 18, 181, 234 : détails techniques.<br/>Fond clair <b>#F2F6FB</b> - RGB 242, 246, 251 : panneaux.'),
 ('Couleurs complémentaires proposées','Blanc #FFFFFF pour les surfaces et le texte sur bleu. Gris #52657C pour les informations secondaires. Rouge #B42318 sur #FFF1F0 pour un risque élevé ; brun #854D0E sur #FFF7E6 pour la prudence ; vert #17603A sur #EAF7EE pour une action confirmée. Toujours accompagner ces couleurs de mots.'),
 ('Hiérarchie proposée','Le bleu nuit porte la reconnaissance. Réserver l’orange au point à retenir et au choix actif. Le bleu d’action reste identifiable dans tout le parcours. Ne pas transformer tous les éléments en boutons orange. Garder suffisamment de blanc pour lire et comparer.'),
 ('Écran et papier','Les codes HEX et RGB sont les références numériques. Les PDF sont livrés en RGB ; aucune valeur CMJN ni teinte Pantone certifiée n’est inventée. Pour le tirage, convertir avec le profil demandé par l’imprimeur et valider une épreuve. Les affiches A4 et flyers A5 ont des marges blanches et sont à imprimer à 100 %.')]),
('Typographie et mise en page',[
 ('Familles de référence','Montserrat pour les titres, Inter pour le texte. Les fichiers inclus sont Montserrat 600 / 700 et Inter 400 / 600, avec leurs licences OFL. La police reste incorporée aux PDF ; le prototype charge les fichiers locaux, sans requête réseau. [Familles : D1, p. 27 ; graisses : proposition]'),
 ('Échelle proposée','Interface : texte courant 16 px, interligne 1,5 ; titre de page 32 px sur ordinateur et 26 px sur mobile ; information secondaire 14 px minimum. Document : corps 10 à 12 pt selon format ; titres 20 à 32 pt. Une information essentielle ne doit pas être portée seulement par une petite note.'),
 ('Grille et rythme','Base d’espacement de 8 px : 8, 16, 24, 32, 48 et 64. Marges de 24 à 40 px sur ordinateur, 16 à 24 px sur téléphone. Les cartes regroupent un sujet, sa preuve et son action. Alignement à gauche ; titres courts ; une seule action principale par bloc.'),
 ('Iconographie','Pictogrammes simples et légendés. Le bouclier exprime une vérification, jamais une certification. Les captures et graphiques doivent préciser si leurs données sont fictives. Ne pas intégrer un nom de partenaire, une certification ou un témoignage non fourni.'),
 ('Formats','Publication carrée : 1080 × 1080 ; portrait : 1080 × 1350 ; story : 1080 × 1920 ; bannière : 1584 × 396 ; affiche : A4 ; flyer : A5. Ce sont les formats de livraison de ce dossier, pas une garantie des spécifications futures des réseaux.')]),
('Lisibilité et composants',[
 ('Contrastes calculés','Rapports sRGB calculés dans le générateur : '+contrasts+'. Les paires blanc/orange et blanc/cyan sont réservées aux décorations, pas au texte courant. Utiliser le bleu nuit sur orange ou cyan.'),
 ('Actions','Bouton principal bleu #07478E avec texte blanc. Bouton secondaire blanc, texte et bord bleu. Sélection orange avec texte bleu nuit. Focus clavier visible en bleu avec marge blanche. Zone tactile d’au moins 48 × 48 px dans le prototype, en traduction du minimum 48 dp demandé. [D3, p. 22]'),
 ('Alertes et preuves','Une alerte contient un niveau, une raison et une action. Exemples : « Prudence : une information manque. Vérifiez la source. » ; « Risque élevé : un paiement est demandé. Ne payez pas, recherchez l’organisme par vous-même. » Ne jamais afficher seulement une couleur.'),
 ('États prévus','Chargement : progression et annulation. Aucun résultat : modifier les filtres. Hors ligne : préciser que seuls les dossiers conservés sont accessibles. Erreur de source : expliquer et proposer le site officiel. Un état désactivé explique sa cause.'),
 ('Contrôle humain','Les rapports de contraste ne constituent pas un audit complet d’accessibilité. Les essais clavier, lecteur d’écran, zoom à 200 %, appareil modeste et compréhension utilisateur restent à réaliser sur l’application de production. [D1, p. 24 ; D4, p. 13]')]),
('Voix, usage et adoption',[
 ('Texte de présentation proposé','Opportunex est un projet porté par ETS Monthe Network pour aider chacun à trouver des opportunités publiques, à examiner les signes d’arnaque et à construire sa candidature. Sa génération 3 est en développement, avec une attention particulière au début de carrière et au contrôle des données.'),
 ('Messages et appels à l’action','« Découvrez le projet sur monthenetwork.com. »<br/>« Une offre vous demande de payer ? Prenez le temps de vérifier. »<br/>« Votre premier CV commence par des faits vrais. »<br/>Sur un support présentant une future fonction, conserver « Version 3 en développement ».'),
 ('Co-signature','Afficher Opportunex comme produit et ETS Monthe Network comme éditeur. Toute marque partenaire reste distincte et nécessite son fichier et son accord. Ne pas reprendre les logos des organismes du catalogue de sources comme s’ils soutenaient Opportunex.'),
 ('Droits et validation','D1, p. 33 indique que l’usage du nom et du logo est défini par ETS Monthe Network. Aucune nouvelle licence de marque n’est accordée par ce dossier. Les textes et gabarits peuvent être révisés ; l’éditeur confirme leur statut avant d’en faire une charte officielle.'),
 ('Fiche d’adoption','Version de cette proposition : 1.0.<br/>Décideur : ETS Monthe Network.<br/>Référent : ING Momo Godi Yvan.<br/>Date et décision d’adoption : à compléter.<br/>Les fichiers de référence, les règles nouvelles et les conditions d’utilisation doivent être examinés ensemble.')])]
doc('02_Charte_graphique/Charte_graphique_Opportunex.pdf','Charte graphique','Identité de référence et règles de déclinaison proposées pour adoption.',charte)

# Original logo on a reference sheet and two proposed lockups.
for stem,dark in [('Signature_horizontale_claire',False),('Signature_horizontale_sombre',True)]:
 p=OUT/f'01_Logo/{stem}.pdf';c=canvas.Canvas(str(p),pagesize=(900,240));box(c,0,0,900,240,N if dark else '#FFFFFF');logo(c,42,70,100)
 line(c,'Opportunex',170,125,46,'#FFFFFF' if dark else N,'Montserrat700');line(c,'Trouver, vérifier et construire sa chance',173,86,16,'#FFFFFF' if dark else B)
 line(c,'Composition proposée à partir du logo extrait des dossiers',42,24,10,'#D8E7F7' if dark else G);c.save()
c=canvas.Canvas(str(OUT/'01_Logo/Planche_logo_reference.pdf'),pagesize=(595,842));logo(c,42,710,70);line(c,'Logo de référence',135,735,24,N,'Montserrat700');logo(c,198,380,200)
para(c,'Pictogramme original extrait du cahier des charges, p. 1. PNG transparent de 400 × 400 pixels. Aucun redessin ni agrandissement du fichier maître.',42,280,510,12)
para(c,'Le PDF conserve une image matricielle. Il ne constitue pas un original vectoriel. Les signatures horizontales sont des compositions complémentaires proposées.',42,190,510,11);footer(c,1,'Logo de référence');c.save()
(OUT/'01_Logo/LIRE_AVANT_USAGE.txt').write_text('Logo extrait sans retouche de D1, page 1, image X4. PNG RGBA 400 x 400. Identité employée par les six dossiers, pas preuve de dépôt de marque. Original vectoriel non fourni. Signatures horizontales : compositions proposées. Usage du nom et du logo : ETS Monthe Network, D1 p. 33.\n',encoding='utf-8')

# Preserve the original four PDF pages containing eight mockups.
src=ROOT/'docs/Opportunex_3_Dossier_de_conception.pdf'
writer=PdfWriter();reader=PdfReader(src)
for i in range(18,22):writer.add_page(reader.pages[i])
with (OUT/'03_Maquettes/References/Maquettes_originales_D3_pages_19_22.pdf').open('wb') as f:writer.write(f)
for p in sorted((ROOT/'docs').glob('*.pdf')):shutil.copy2(p,OUT/'06_Sources'/p.name)
tokens={'source':'D1 p.27','status':'Couleurs et familles documentées ; autres valeurs proposées','colors':{'navy':N,'blue':B,'orange':O,'cyan':C,'surface':F,'white':'#FFFFFF','muted':G},'fonts':{'heading':'Montserrat','body':'Inter'},'spacing':[8,16,24,32,48,64],'minTarget':48}
(OUT/'02_Charte_graphique/design-tokens.json').write_text(json.dumps(tokens,ensure_ascii=False,indent=2),encoding='utf-8')
(OUT/'02_Charte_graphique/tokens.css').write_text(':root{--navy:#052651;--blue:#07478E;--orange:#F89E14;--cyan:#12B5EA;--surface:#F2F6FB;--muted:#52657C;--radius:12px;--target:48px}\n',encoding='utf-8')

print('Base documents and source assets built',flush=True)

# Ready-to-use communication layouts. PDF text remains editable in a layout editor;
# all text and coordinates can also be changed in this source script.
supports=[
 ('01_Publication_decouverte',1080,1080,'LE PROJET OPPORTUNEX',['Trouver.','Vérifier.','Construire.'],'Des opportunités publiques. Des choix mieux informés. Un début de carrière fondé sur vos compétences.','Découvrez le projet',N),
 ('02_Publication_premier_CV',1080,1350,'PREMIÈRE CARRIÈRE',['Pas encore','d’expérience ?','Des preuves, déjà.'],'Études, bénévolat, projets personnels : votre premier CV commence par des faits vrais.','Découvrez la démarche',F),
 ('03_Story_bouclier',1080,1920,'PRENDRE LE TEMPS DE VÉRIFIER',['On vous demande','de payer','pour postuler ?'],'N’envoyez ni argent ni code secret. Recherchez l’annonce auprès de l’organisme officiel. Le bouclier Opportunex est conçu pour expliquer les signaux de risque.','Découvrez le projet',N),
 ('04_Banniere_projet',1584,396,'OPPORTUNEX 3 EN DÉVELOPPEMENT',['Votre prochaine étape','commence par une source.'],'Trouver, vérifier et construire sa chance.','monthenetwork.com',N),
 ('05_Affiche_A4',595,842,'OPPORTUNEX / PRÉSENTATION DU PROJET',['Trouver une piste.','Vérifier sa source.','Préparer la suite.'],'Emploi, stage, bourse, formation : Opportunex veut vous aider à examiner les opportunités et à construire votre candidature.','Découvrez le projet',F),
 ('06_Flyer_A5',420,595,'OPPORTUNEX',['Votre premier CV.','Vos vrais atouts.'],'Un parcours prévu pour identifier vos compétences, choisir un projet et présenter des preuves concrètes.','Découvrez le projet',F),
 ('07_Carrousel_1',1080,1080,'VÉRIFIER UNE OFFRE / 1 SUR 3',['Commencez','par la source.'],'Retrouvez l’annonce sur le site de l’organisme. Une copie ou un message transféré ne suffit pas.','Gardez ce réflexe',F),
 ('08_Carrousel_2',1080,1080,'VÉRIFIER UNE OFFRE / 2 SUR 3',['Lisez ce qui','est précisé.'],'Date limite, conditions et pièces demandées. Une information absente doit rester « Non précisé ».','Comparez les informations',F),
 ('09_Carrousel_3',1080,1080,'VÉRIFIER UNE OFFRE / 3 SUR 3',['Un doute ?','Faites une pause.'],'Aucun signal détecté ne signifie pas qu’une annonce est sûre. Vérifiez avant d’envoyer vos documents.','Découvrez Opportunex',N),
]
support_index=[]
for stem,w,h,kicker,heads,body,cta,bg in supports:
 p=OUT/f'04_Supports/{stem}.pdf';c=canvas.Canvas(str(p),pagesize=(w,h));c.setTitle(stem.replace('_',' '));dark=bg==N;ink='#FFFFFF' if dark else N;mut='#D8E7F7' if dark else G
 # White printable margins for paper assets; social assets use full bleed.
 margin=30 if w<600 else 64; box(c,0,0,w,h,'#FFFFFF' if w<600 else bg)
 if w<600:box(c,margin,margin,w-2*margin,h-2*margin,F)
 x=margin+(20 if w<600 else 0);usable=w-2*x
 if h<500:
  logo(c,x,h-128,64);line(c,'Opportunex',x+84,h-103,31,ink,'Montserrat700')
  line(c,kicker,x,h-160,13,O);yy=h-201
  for t in heads:line(c,t,x,yy,41,ink,'Montserrat700');yy-=51
  line(c,body,w*.61,h-145,17,mut);line(c,cta,w*.61,h-208,25,O,'Inter600')
 else:
  sz=48 if w<600 else 92;logo(c,x,h-x-sz,sz);line(c,'Opportunex',x+sz+18,h-x-sz*.65,20 if w<600 else 38,ink,'Montserrat700')
  yy=h-x-sz-45;line(c,kicker,x,yy,8 if w<600 else 17,B if not dark else '#D8E7F7','Inter600');yy-=45 if w<600 else 85
  ts=29 if w<600 else (63 if w==1080 else 60)
  for t in heads:line(c,t,x,yy,ts,ink,'Montserrat700');yy-=ts*1.26
  yy-=20;box(c,x,yy,52 if w<600 else 100,5 if w<600 else 8,O);yy-=28 if w<600 else 50
  yy=para(c,body,x,yy,usable,12 if w<600 else 29,ink,leading=18 if w<600 else 43)
  if stem=='05_Affiche_A4':
   for k,(a,b) in enumerate([('01 / TROUVER','Retrouver une opportunité et son origine.'),('02 / VÉRIFIER','Comprendre les critères et les signaux de risque.'),('03 / CONSTRUIRE','Préparer une candidature à partir de faits vrais.')]):
    by=yy-52-k*67
    line(c,a,x,by,11,B,'Inter600');line(c,b,x,by-21,10,N)
  bottom=95 if w<600 else (320 if h>1500 else 180)
  bh=36 if w<600 else 66;box(c,x,bottom,usable,bh,O);line(c,cta,x+14,bottom+12 if w<600 else bottom+22,13 if w<600 else 26,N,'Inter600')
  line(c,'monthenetwork.com',x,bottom-22 if w<600 else bottom-52,12 if w<600 else 27,ink,'Inter600')
  para(c,'Version 3 en développement. Aucune promesse d’emploi ni de sécurité absolue.',x,60 if w<600 else 102,usable,7 if w<600 else 16,mut)
  line(c,'ETS Monthe Network',x,42 if w<600 else 48,7 if w<600 else 15,mut)
 c.save();support_index.append({'fichier':stem,'largeur':w,'hauteur':h,'titre':' '.join(heads),'texte':body,'cta':cta,'statut':'Création proposée, version 3 en développement'})
(OUT/'07_Sources_editables/supports.json').write_text(json.dumps(support_index,ensure_ascii=False,indent=2),encoding='utf-8')

kit_pages=[
('Kit réseaux sociaux - textes prêts à adapter',[
 ('Publication découverte / support 01','Chercher une opportunité, c’est aussi savoir d’où elle vient. Opportunex est un projet porté par ETS Monthe Network pour aider à trouver des opportunités publiques, à examiner les signaux d’arnaque et à préparer sa candidature. Sa génération 3 est en développement. Découvrez le projet : https://monthenetwork.com. #Opportunex #Orientation #Opportunités'),
 ('Premier CV / support 02','Pas encore d’expérience professionnelle ? Vos études, vos projets et votre bénévolat peuvent déjà apporter des preuves. Opportunex prépare une démarche qui relie compétences, projets et premier CV. Présentez ce que vous savez réellement faire. Version 3 en développement. https://monthenetwork.com. #PremierCV #PremièreCarrière'),
 ('Vigilance / support 03','Une offre vous demande de payer pour postuler ? Prenez le temps de vérifier. N’envoyez ni argent ni code secret ; recherchez l’organisme par vous-même. Le projet Opportunex prévoit un bouclier qui explique les signaux observés. Aucune détection n’est infaillible. https://monthenetwork.com. #Vigilance #Opportunex'),
 ('Carrousel / supports 07 à 09','Trois réflexes avant de candidater : retrouver la source, relire les conditions, faire une pause en cas de doute. Enregistrez ces repères et partagez-les avec une personne qui prépare son avenir. Opportunex 3 est en développement. Découvrez le projet sur https://monthenetwork.com.'),
 ('Texte alternatif','01 : Logo Opportunex et message « Trouver. Vérifier. Construire. », sur fond bleu nuit.<br/>02 : Message « Pas encore d’expérience ? Des preuves, déjà. », destiné aux débutants.<br/>03 : Alerte sur les demandes de paiement pour postuler.<br/>07-09 : Trois conseils successifs pour vérifier une offre ; les textes complets sont dans la légende.')]),
('Kit communauté - échanges et modération',[
 ('Message WhatsApp / SMS','Découvrez Opportunex, un projet d’ETS Monthe Network pour chercher des opportunités publiques, examiner les signaux d’arnaque et préparer sa candidature. La génération 3 est en développement. Présentation : https://monthenetwork.com. Ne transmettez aucun code secret dans une conversation.'),
 ('Réponse à « Est-ce disponible sur Android ? »','La génération 3 prévoit Android, Windows et Linux. Les dossiers fournis ne présentent pas encore de paquet installable de cette génération. Consultez le portail de référence pour les versions effectivement proposées.'),
 ('Réponse à « Est-ce que je vais trouver un emploi ? »','Opportunex vise à vous aider à chercher et à préparer votre démarche. Le projet ne garantit ni emploi, ni bourse, ni sélection. L’organisme qui publie l’offre reste responsable de sa procédure.'),
 ('Réponse à une annonce suspecte','Ne publiez pas votre CV, vos codes ou vos pièces d’identité ici. Recherchez l’organisme par un canal officiel indépendant du message reçu. Les indices de risque doivent être vérifiés ; ils ne permettent pas d’accuser publiquement une personne.'),
 ('Règles de modération proposées','Répondre avec des faits et préciser la version concernée. Masquer les coordonnées personnelles exposées. Ne jamais réclamer d’argent ni de code Mobile Money. Ne pas promettre une fonction absente. Les demandes de support ou de presse renvoient au contact que l’éditeur aura confirmé sur le portail.')]),
('Kit presse - présentation de référence',[
 ('Titre proposé','Opportunex : rendre les opportunités plus lisibles et aider chacun à préparer sa candidature'),
 ('Texte de présentation','Porté par ETS Monthe Network et conçu par ING Momo Godi Yvan, Opportunex veut réunir recherche d’opportunités publiques, explication des critères et accompagnement du début de carrière. Sa signature résume cette ambition : « Trouver, vérifier et construire sa chance ».<br/><br/>La génération 3 est en développement. Les dossiers du projet décrivent un moteur Rust, une première orientation, un générateur de CV Word et un service de dons testés sous Linux. Les interfaces complètes, la collecte réseau et les paquets restent à finaliser. Les dons ont été simulés ; il ne s’agit pas d’une ouverture des paiements réels.<br/><br/>Le projet prévoit une utilisation sur Windows, Linux et Android, avec des données conservées sur l’appareil, une IA facultative et des alertes expliquées. Il s’adresse aussi aux personnes sans expérience, sans CV ou avec une connexion limitée.<br/><br/>Opportunex ne garantit pas une sélection et ne certifie pas l’innocuité d’une annonce. Un score de correspondance, une condition d’éligibilité et un niveau de risque sont des informations distinctes. Présentation du projet : https://monthenetwork.com.'),
 ('Note pour le journaliste','État décrit par les dossiers datés du 29 décembre 2026. Ce texte est un projet de présentation, pas un communiqué de sortie daté. Aucun témoignage, citation personnelle, résultat d’adoption ou partenaire n’a été inventé. Sources : D1 p. 3-7 ; D4 p. 3, 11-14 ; D6 p. 3.'),
 ('Matériel presse','Logo : 01_Logo. Signature : couvertures D1-D6. Visuels : 04_Supports. Maquettes d’origine : 03_Maquettes/References. Contact presse : coordonnées à confirmer par l’éditeur avant diffusion ; aucune adresse de courriel n’est supposée.')]),
('Kit partenaires - proposition de collaboration',[
 ('Message d’approche','Objet : échange autour du projet Opportunex<br/><br/>Bonjour,<br/>ETS Monthe Network développe Opportunex pour aider les personnes à trouver des opportunités publiques, à examiner les signes d’arnaque et à préparer leur candidature. Nous souhaitons échanger sur les difficultés que rencontrent les publics que vous accompagnez, notamment les débutants et les personnes peu équipées.<br/><br/>Une collaboration pourrait porter sur la relecture des parcours, des ateliers de compréhension ou des retours sur les maquettes. La génération 3 est encore en développement : aucun partenariat ni déploiement auprès de vos publics n’est présumé.<br/><br/>Vous trouverez le dossier de présentation et les maquettes en pièce jointe. Si le sujet correspond à vos priorités, nous pouvons préciser ensemble un cadre d’essai.<br/><br/>ING Momo Godi Yvan<br/>ETS Monthe Network<br/>https://monthenetwork.com'),
 ('Trois contributions possibles','Accompagnement : relire les parcours avec les publics concernés.<br/>Expertise métiers : vérifier les compétences et les projets proposés.<br/>Évaluation : observer la compréhension des sources, des alertes et du contrôle des données.'),
 ('Cadre d’un pilote à convenir','Définir le public, le nombre de participants, la durée, le responsable et le canal de retour. Utiliser des profils fictifs lors de la première démonstration. Séparer la participation à l’atelier d’un éventuel consentement au traitement de données. Aucun logo partenaire ne sera ajouté sans accord.'),
 ('Mesures suggérées','Compréhension d’une fiche, capacité à distinguer score et éligibilité, identification d’une information manquante et réussite d’une action dans la maquette. Ces mesures sont un protocole proposé, pas des résultats déjà obtenus.')]),
('Kit atelier - déroulé de 30 minutes',[
 ('Objectif','À la fin de l’atelier, une personne doit pouvoir distinguer une source, un score et une alerte, puis choisir une prochaine étape de candidature. Support : prototype local et maquettes originales. Annoncer dès le départ qu’il s’agit d’une démonstration fictive.'),
 ('0 à 5 minutes - comprendre le besoin','Demander quels obstacles rendent une recherche difficile. Ne recueillir ni CV réel, ni numéro, ni identifiant. Présenter les trois verbes : trouver, vérifier, construire.'),
 ('5 à 12 minutes - lire une opportunité','Ouvrir Accueil, puis Résultats et Fiche. Faire lire « Non précisé », le score et l’éligibilité. Demander : quelle information manque avant de décider ? Rappeler que le bouton de source du prototype ouvre seulement une explication.'),
 ('12 à 18 minutes - prendre du recul','Montrer Bouclier. Expliquer la demande de paiement fictive, les motifs et le conseil de vérification. « Aucun signal » ne serait pas une garantie. Ne contacter aucun organisme ni auteur de message pendant l’exercice.'),
 ('18 à 25 minutes - construire une preuve','Ouvrir Carrière puis CV. Choisir un projet simple et décrire une preuve attendue. Ne pas ajouter une compétence absente du profil pour améliorer artificiellement le CV.'),
 ('25 à 30 minutes - recueillir les retours','Faire nommer une action utile, une phrase confuse et une information manquante. Utiliser le formulaire CSV livré, sans nom de participant. Expliquer les limites du prototype et la suite du développement.')]),
('Kit présentation - discours et séquence',[
 ('Pitch de 30 secondes','Opportunex est un projet d’ETS Monthe Network pour aider chacun à trouver des opportunités publiques, à vérifier les signes de risque et à construire sa candidature. Sa génération 3, en développement, place le début de carrière et le contrôle des données au cœur du parcours. Une source visible, une explication compréhensible et une prochaine action concrète : voilà ce que nous voulons apporter.'),
 ('Séquence de 3 minutes','1. Le problème : offres dispersées, informations absentes et arnaques.<br/>2. Le parcours : chercher, lire une source, comparer, préparer.<br/>3. Le début de carrière : compétences, projet, preuve, premier CV.<br/>4. Le contrôle : mode manuel et consentement explicite.<br/>5. L’état : moteur testé, interfaces et paquets à terminer.<br/>6. L’invitation : découvrir le projet ou contribuer à la relecture.'),
 ('Biographie courte','ING Momo Godi Yvan est présenté dans les dossiers comme concepteur et développeur principal d’Opportunex, au sein d’ETS Monthe Network. Le projet est documenté dans le cadre d’un Master en sécurité des systèmes d’information. Ne pas transformer ce cadre universitaire en certification ou en diplôme obtenu. [D1, p. 1, 7]'),
 ('Pièces à joindre','Analyse_des_six_dossiers.pdf ; Charte_graphique_Opportunex.pdf ; Maquettes_originales_D3_pages_19_22.pdf ; une publication découverte ; le logo PNG. Préférer un lien vers le portail à une pièce jointe logicielle non validée.'),
 ('Signature de courriel','Le modèle HTML fourni contient le nom du porteur, l’entreprise et le portail. Il ne contient ni téléphone ni adresse de courriel inventés. Le modèle reste à copier et adapter dans la messagerie ; aucun message n’est envoyé par ce dossier.')]),
('Calendrier et consignes de diffusion',[
 ('Séquence éditoriale proposée sur deux semaines','J1 : découverte du projet, support 01.<br/>J3 : premier CV, support 02.<br/>J5 : vigilance, support 03.<br/>J8 : carrousel 07 à 09.<br/>J10 : présentation des maquettes, lien vers le prototype local en atelier.<br/>J12 : relecture partenaires, message du kit dédié.<br/>J14 : synthèse des retours, sans données personnelles ni chiffres inventés.'),
 ('Adaptation avant publication','Confirmer l’état réel de la version citée, les coordonnées de contact et les droits sur les éléments ajoutés. Conserver la mention de développement tant qu’elle s’applique. L’accès au portail n’a pas permis d’établir un statut de diffusion actuel dans cette mission ; les faits produit sont donc rattachés aux dossiers.'),
 ('Fichiers et impression','PNG : visuels numériques. PDF : lecture et impression. A4/A5 : taille réelle, marges blanches, pas de fond perdu. Les couleurs sont RGB ; demander l’épreuve et la conversion de profil à l’imprimeur. Le logo maître est limité à 400 px. Les supports sont des créations proposées.'),
 ('Mesurer sans inventer','Noter les publications réellement diffusées, les questions reçues et les retours qualitatifs. Remplir les résultats après la campagne. Le calendrier CSV contient des échéances relatives, pas des dates de lancement confirmées.'),
 ('Règle de cohérence','Le projet ne vend pas une garantie d’emploi ou de sécurité. Les données d’un atelier ne deviennent pas automatiquement des témoignages publiables. Toute communication future doit rester cohérente avec la version réellement installable et les limites documentées.')])]
doc('05_Kits/Kits_de_communication.pdf','Kits de communication','Textes, argumentaires et déroulés pour présenter le projet avec justesse.',kit_pages)
for i,(heading,blocks) in enumerate(kit_pages,1):
 (OUT/f'05_Kits/{i:02}_{["Reseaux_sociaux","Communaute","Presse","Partenaires","Atelier","Presentation","Diffusion"][i-1]}.md').write_text('# '+heading+'\n\n'+'\n\n'.join('## '+sub+'\n\n'+txt.replace('<br/>','\n') for sub,txt in blocks),encoding='utf-8')
with (OUT/'05_Kits/Calendrier_editorial.csv').open('w',encoding='utf-8-sig',newline='') as f:
 wr=csv.writer(f,delimiter=';');wr.writerow(['Jour relatif','Sujet','Fichier','Canal proposé','Statut','Résultats à renseigner'])
 for j,s,a,ch in [('J1','Découverte','01_Publication_decouverte','Réseaux sociaux'),('J3','Premier CV','02_Publication_premier_CV','Réseaux sociaux'),('J5','Vigilance','03_Story_bouclier','Story et communauté'),('J8','Vérifier une offre','07 à 09_Carrousel','Réseaux sociaux'),('J10','Lire les maquettes','03_Maquettes','Atelier'),('J12','Relecture partenaires','04_Partenaires.md','Courriel à préparer'),('J14','Retours qualitatifs','05_Atelier.md','Interne')]:wr.writerow([j,s,a,ch,'Proposition non programmée',''])
(OUT/'05_Kits/Retours_atelier.csv').write_text('Code anonyme;Parcours essayé;Action comprise;Difficulté observée;Proposition;Suite donnée\n',encoding='utf-8-sig')
(OUT/'05_Kits/Signature_courriel.html').write_text('<!doctype html><html lang="fr"><meta charset="utf-8"><title>Signature Opportunex</title><body><div style="font-family:Arial,sans-serif;color:#052651;border-left:4px solid #F89E14;padding:12px 18px"><b>ING Momo Godi Yvan</b><br>Concepteur et développeur principal · Opportunex<br>ETS Monthe Network<br><a style="color:#07478E" href="https://monthenetwork.com">monthenetwork.com</a><br><small>Trouver, vérifier et construire sa chance</small></div></body></html>',encoding='utf-8')
print('Supports and communication kits built',flush=True)
shutil.copy2(ROOT/'tmp/pdfs/prototype.html',OUT/'03_Maquettes/Prototype/index.html')
(OUT/'03_Maquettes/LIRE_MOI.md').write_text('''# Maquettes Opportunex

## Références originales
Le PDF References/Maquettes_originales_D3_pages_19_22.pdf reproduit les pages 19 à 22 du dossier de conception sans modifier leur contenu :
1. Accueil ordinateur (D3 p.19)
2. Fiche opportunité (D3 p.19)
3. Dons (D3 p.20)
4. Bouclier Android (D3 p.20)
5. Sécurité Android (D3 p.20)
6. Première carrière (D3 p.21)
7. CV ATS (D3 p.21)
8. Automatisation (D3 p.22)

## Prototype complémentaire
Ouvrir Prototype/index.html dans un navigateur. Aucun serveur ni installation nécessaire. Dix vues sont accessibles par la navigation : les huit parcours de référence et deux compléments, Résultats et Mes dossiers. Les dispositions sont adaptées à un écran de bureau et à un téléphone.

Parcours conseillé : Accueil > Rechercher > Fiche > Suivre > Mes dossiers, puis Carrière > CV, Bouclier, Sécurité, Automatiser et Soutenir.

Les clics sont simulés. La recherche ne consulte aucun site, le score n'est pas calculé, le CV n'est pas exporté, la sauvegarde ne lit aucun fichier et aucun paiement ni message n'est envoyé. Le suivi est conservé uniquement en mémoire pendant la session. Les annonces, noms, dates et indicateurs sont fictifs. Les dates de D3 sont conservées comme exemples historiques de conception, pas comme offres en cours.

Ce prototype est une nouvelle déclinaison de présentation ; ce n'est ni l'application Tauri/Next.js livrée, ni une preuve d'implémentation. Les huit maquettes originales restent la référence documentaire.
''',encoding='utf-8')
(OUT/'04_Supports/LIRE_MOI.md').write_text('''# Supports de communication

Neuf visuels originaux déclinés à partir de l'identité documentaire : découverte 1080 × 1080, premier CV 1080 × 1350, story 1080 × 1920, bannière 1584 × 396, affiche A4, flyer A5, carrousel de trois images 1080 × 1080.

PNG : usage numérique. PDF : lecture, mise en page et impression. Les dimensions des quatre formats sociaux sont choisies pour ce dossier, sans certification d'un canal. L'affiche et le flyer sont livrés au format fini avec marges blanches, sans fond perdu. Imprimer à 100 % ; couleurs RGB à convertir selon le profil de l'imprimeur après épreuve.

Les créations sont proposées pour adoption. Conserver le contexte de développement de la génération 3. Les messages publics ne prétendent pas que le produit est terminé et ne constituent pas une collecte de dons.

Textes modifiables : 07_Sources_editables/supports.json. Mise en page reproductible : générateur Python fourni. Maquettes et galerie : HTML/CSS modifiables. Le logo intégré est matriciel (400 × 400) ; les textes et formes des PDF sont vectoriels.
''',encoding='utf-8')
print('Prototype and guides built',flush=True)
