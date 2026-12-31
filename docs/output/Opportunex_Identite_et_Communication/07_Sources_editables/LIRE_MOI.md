# Modifier les livrables

Pour les textes : éditer les fichiers Markdown et supports.json. Pour les maquettes : éditer ../03_Maquettes/Prototype/index.html (HTML/CSS/JavaScript autonome). Pour les couleurs : modifier les tokens CSS/JSON en cohérence avec la charte. Les PDF contiennent des formes et textes vectoriels, plus le logo matriciel d'origine.

Les scripts Python livrés documentent la fabrication et les coordonnées de mise en page. Ils sont fournis comme sources techniques ; ils ne sont pas un installateur portable. Le générateur initial a été exécuté depuis E:/IT Project/opportunex/tmp/pdfs avec Python 3.12, reportlab, pypdf, Pillow et fontTools. Les entrées étaient les PDF de docs/, le logo extrait tmp/pdfs/X4.png, les fichiers variables Montserrat.ttf et Inter.ttf de tmp/authoring, puis le prototype HTML. Le script de catalogues importe build_dossier, utilise Poppler pdftoppm et les captures préalables de Chromium. Adapter les chemins et les noms des modules avant réutilisation ailleurs.

La version HTML du prototype et les polices statiques incluses sont directement réutilisables, sans ces dépendances. Les PDF, PNG, Markdown et CSV sont les livrables finaux. Les fichiers ne contiennent ni secret ni identifiant de service.

Polices : https://github.com/google/fonts/tree/main/ofl/montserrat et https://github.com/google/fonts/tree/main/ofl/inter ; licences OFL jointes dans 02_Charte_graphique/Polices.
