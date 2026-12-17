\# \*\*Aegis — Especificación técnica definitiva\*\*



\# \*\*AEGIS\*\*



\## Intelligent Storage Analysis \& Cleanup



\[CleanC – Windows C Drive Cleaner](https://images.openai.com/static-rsc-4/fyvEN661YaPgrce1vhWrjletLLxpgGNbC20j35Nk6cOew8pmW-jfSx\_fkvRqNGmgcLlsDWgQQCkI-sg3tufijIq-RILMqIL4vL2KOy2EfJSLt77iJtZKAE7\_k9AWWlNPLfniRwr1wSAWl9v7Zb4tjmL\_0i92DfB59rpLS6yulEE?purpose=inline)



\[cdriveclean.com](https://cdriveclean.com/?utm\_source=chatgpt.com)



Rust Core



Tauri 2 + React



Windows + Linux



Rules-based intelligence



Portable + Installer



\*\*Versión de especificación:\*\* 1.0\\

\*\*Estado:\*\* Arquitectura propuesta para implementación\\

\*\*Tipo de producto:\*\* Aplicación de escritorio local-first\\

\*\*Objetivo:\*\* Análisis exhaustivo y limpieza segura del almacenamiento.



\# \*\*1. Definición del producto\*\*



Aegis será una aplicación de escritorio multiplataforma desarrollada en Rust, especializada en analizar, clasificar y optimizar el almacenamiento de dispositivos.



Su principal diferenciador será un motor de recomendaciones basado en reglas deterministas que identifica oportunidades de limpieza y permite ejecutar operaciones seguras.



No será simplemente un analizador de espacio ni un limpiador convencional.



Será una herramienta que combina:



1\. Análisis profundo del sistema de archivos.

2\. Visualización interactiva del almacenamiento.

3\. Identificación de aplicaciones y sus datos.

4\. Detección de archivos temporales, cachés y residuos.

5\. Recomendaciones explicables.

6\. Ejecución controlada de limpiezas.

7\. Protección estricta de archivos y componentes del sistema.

8\. Historial y monitorización del almacenamiento.



\## \*\*1.1. Decisiones de producto\*\*



| Decisión                      | Definición                            |

| ----------------------------- | ------------------------------------- |

| Nombre                        | Aegis                                 |

| Lenguaje principal            | Rust                                  |

| Sistemas operativos iniciales | Windows y Linux                       |

| Interfaz                      | Tauri 2 + React + TypeScript          |

| Motor de análisis             | Rust                                  |

| Motor de recomendaciones      | Reglas deterministas                  |

| Persistencia                  | SQLite                                |

| Limpieza                      | Directa y mediante cuarentena         |

| Distribución                  | Instalador y portable                 |

| Alcance                       | Unidades y directorios seleccionables |

| Conectividad                  | No necesaria                          |

| Procesamiento                 | Local                                 |

| Elevación de privilegios      | Mínima y bajo demanda                 |



\*\*Alcance multiplataforma:\*\* Windows y Linux serán plataformas de primera clase. macOS quedará contemplado en las abstracciones, pero no formará parte de la primera versión funcional.



\## \*\*1.2. Principios fundamentales\*\*



Establecería seis principios no negociables:



\- \*\*Safety first:\*\* ningún archivo se elimina si no existe una autorización explícita mediante una regla de limpieza.

\- \*\*Fail-closed:\*\* ante incertidumbre, se deniega la operación.

\- \*\*Explainability:\*\* toda recomendación debe explicar su origen y evidencia.

\- \*\*Local-first:\*\* los datos del usuario permanecen en su dispositivo.

\- \*\*Performance:\*\* los análisis deben aprovechar el paralelismo sin comprometer la estabilidad.

\- \*\*Separation of concerns:\*\* análisis, clasificación, seguridad y eliminación son responsabilidades independientes.



\# \*\*2. Alcance funcional definitivo\*\*



Organizaría Aegis en ocho módulos principales.



\*\*01. Storage Analyzer\*\*



Exploración completa del almacenamiento, directorios, archivos y espacio ocupado.



Core



\*\*02. Smart Recommendations\*\*



Identificación y clasificación de oportunidades de limpieza.



Core



\*\*03. Security Engine\*\*



Protección del sistema, políticas de acceso y validación de operaciones.



Core



\*\*04. Cleanup Engine\*\*



Eliminación directa controlada, cuarentena y restauración.



Core



\*\*05. Application Intelligence\*\*



Detección de aplicaciones, cachés y datos residuales.



\*\*06. Duplicate Finder\*\*



Detección de archivos idénticos y redundancias.



\*\*07. Storage Insights\*\*



Historial, crecimiento, tendencias y estadísticas.



\*\*08. Cleanup Providers\*\*



Catálogo extensible de limpiadores especializados.



\## \*\*2.1. Storage Analyzer\*\*



Será el módulo encargado de recopilar información del almacenamiento.



\### \*\*Capacidades\*\*



\- Análisis de discos completos.

\- Análisis de particiones.

\- Análisis de directorios específicos.

\- Recorrido recursivo.

\- Cálculo del tamaño lógico y tamaño asignado.

\- Identificación de archivos ocultos.

\- Identificación de archivos sin extensión.

\- Clasificación por extensión.

\- Clasificación por tipo MIME cuando sea útil.

\- Detección de archivos grandes.

\- Detección de directorios vacíos.

\- Detección de archivos antiguos.

\- Detección de enlaces simbólicos.

\- Identificación de archivos inaccesibles.

\- Identificación de enlaces duros cuando el sistema lo permita.



\### \*\*Modos de análisis\*\*



| Modo             | Descripción                                         |

| ---------------- | --------------------------------------------------- |

| Quick Scan       | Metadatos y tamaños, sin hashes                     |

| Full Scan        | Recorrido completo y clasificación                  |

| Deep Scan        | Análisis ampliado, hashes y detecciones adicionales |

| Targeted Scan    | Análisis de directorios seleccionados               |

| Incremental Scan | Actualización a partir de un análisis anterior      |



Deep Scan no debe significar que se leen todos los contenidos de todos los archivos. La lectura completa se reserva para operaciones que realmente la necesiten, como la verificación de duplicados.



\### \*\*Representación\*\*



El frontend tendrá cuatro vistas:



\- Treemap.

\- Directory Tree.

\- File Explorer.

\- Extension Breakdown.



También permitirá alternar entre tamaño lógico, tamaño asignado y cantidad de elementos.



Una precisión importante: en sistemas de archivos con compresión, sparse files, enlaces duros y deduplicación, el espacio recuperable real puede diferir del tamaño aparente de los archivos.



Aegis deberá mostrar estas diferencias en lugar de sumar indiscriminadamente los tamaños lógicos.



\## \*\*2.2. Smart Recommendations\*\*



Este será el módulo de mayor importancia comercial y técnica.



Cada candidato será evaluado mediante:



\- Tipo de archivo.

\- Ubicación.

\- Aplicación asociada.

\- Regla aplicable.

\- Evidencias disponibles.

\- Estado de la aplicación.

\- Dependencias conocidas.

\- Riesgos de eliminación.

\- Posibilidad de regeneración.

\- Método de limpieza permitido.



Las recomendaciones se dividirán en:



| Estado      | Significado                      | Acción                     |

| ----------- | -------------------------------- | -------------------------- |

| Safe        | Candidato validado por regla     | Limpiable                  |

| Conditional | Requiere condiciones adicionales | Limpiable tras validación  |

| Review      | Necesita intervención humana     | Sin eliminación automática |

| Protected   | Protegido por política           | No limpiable               |

| Forbidden   | Prohibido explícitamente         | Nunca limpiable            |



El motor tendrá dos resultados independientes:



1\. Clasificación de seguridad.

2\. Recomendación de utilidad.



Un archivo puede ser seguro de eliminar técnicamente, pero no ser recomendable eliminarlo porque su beneficio sea insignificante.



Por ejemplo, una caché de 5 MB podría ser limpiable, pero no justificar una operación.



\## \*\*2.3. Application Intelligence\*\*



El catálogo inicial debe reconocer aplicaciones y ecosistemas de Windows y Linux.



\*\*Windows:\*\*



\- Navegadores.

\- Discord.

\- Spotify.

\- Steam.

\- Aplicaciones instaladas mediante MSIX.

\- Herramientas de desarrollo.

\- Gestores de paquetes.



\*\*Linux:\*\*



\- Aplicaciones Flatpak.

\- Aplicaciones Snap.

\- Paquetes DEB y RPM.

\- Navegadores.

\- Steam.

\- Gestores de paquetes.

\- Herramientas de desarrollo.



Los directorios residuales solo se considerarán datos huérfanos cuando exista evidencia suficiente.



Por ejemplo, una carpeta que se llama `Discord` no demuestra por sí sola que sea un residuo de una aplicación desinstalada.



\## \*\*2.4. Cleanup Providers\*\*



Los limpiadores serán componentes especializados.



Cada proveedor implementará un contrato común y declarará:



\- Identificador.

\- Nombre.

\- Sistema operativo compatible.

\- Aplicación o ecosistema asociado.

\- Ubicaciones reconocidas.

\- Tipos de datos que puede limpiar.

\- Reglas aplicables.

\- Operaciones permitidas.

\- Advertencias.

\- Requisitos de privilegios.



El catálogo inicial incluirá:



| Provider                | Operaciones                 |

| ----------------------- | --------------------------- |

| Browser Cleaner         | Cachés verificadas          |

| Application Cleaner     | Datos temporales            |

| Development Cleaner     | Cachés de herramientas      |

| Package Manager Cleaner | Cachés de paquetes          |

| Steam Cleaner           | Cachés verificadas          |

| Orphan Data Detector    | Identificación de residuos  |

| Trash Manager           | Administración de papeleras |



Los proveedores serán implementaciones nativas de Rust dentro del proceso de Aegis.



No permitiría ejecutar scripts arbitrarios de terceros durante las primeras versiones.



\# \*\*3. Arquitectura general\*\*



La arquitectura tendrá tres grandes capas:



1\. Presentation Layer.

2\. Application Layer.

3\. Domain \& Infrastructure Layer.



\## \*\*3.1. Diagrama general\*\*



\\#chatgpt-mermaid-\\\_r\_hu\\\_{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;fill:rgb(237, 237, 237);}@keyframes edge-animation-frame{from{stroke-dashoffset:0;}}@keyframes dash{to{stroke-dashoffset:0;}}#chatgpt-mermaid-\\\_r\_hu\\\_ .edge-animation-slow{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 50s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\\\_r\_hu\\\_ .edge-animation-fast{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 20s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\\\_r\_hu\\\_ .error-icon{fill:rgb(48, 48, 48);}#chatgpt-mermaid-\\\_r\_hu\\\_ .error-text{fill:rgb(237, 237, 237);stroke:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_hu\\\_ .edge-thickness-normal{stroke-width:1px;}#chatgpt-mermaid-\\\_r\_hu\\\_ .edge-thickness-thick{stroke-width:3.5px;}#chatgpt-mermaid-\\\_r\_hu\\\_ .edge-pattern-solid{stroke-dasharray:0;}#chatgpt-mermaid-\\\_r\_hu\\\_ .edge-thickness-invisible{stroke-width:0;fill:none;}#chatgpt-mermaid-\\\_r\_hu\\\_ .edge-pattern-dashed{stroke-dasharray:3;}#chatgpt-mermaid-\\\_r\_hu\\\_ .edge-pattern-dotted{stroke-dasharray:2;}#chatgpt-mermaid-\\\_r\_hu\\\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_hu\\\_ .marker.cross{stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_hu\\\_ svg{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;}#chatgpt-mermaid-\\\_r\_hu\\\_ p{margin:0;}#chatgpt-mermaid-\\\_r\_hu\\\_ .label{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";color:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_hu\\\_ .cluster-label text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_hu\\\_ .cluster-label span{color:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_hu\\\_ .cluster-label span p{background-color:transparent;}#chatgpt-mermaid-\\\_r\_hu\\\_ .label text,#chatgpt-mermaid-\\\_r\_hu\\\_ span{fill:rgb(237, 237, 237);color:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_hu\\\_ .node rect,#chatgpt-mermaid-\\\_r\_hu\\\_ .node circle,#chatgpt-mermaid-\\\_r\_hu\\\_ .node ellipse,#chatgpt-mermaid-\\\_r\_hu\\\_ .node polygon,#chatgpt-mermaid-\\\_r\_hu\\\_ .node path{fill:rgb(9, 23, 44);stroke:rgb(31, 78, 148);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_hu\\\_ .rough-node .label text,#chatgpt-mermaid-\\\_r\_hu\\\_ .node .label text,#chatgpt-mermaid-\\\_r\_hu\\\_ .image-shape .label,#chatgpt-mermaid-\\\_r\_hu\\\_ .icon-shape .label{text-anchor:middle;}#chatgpt-mermaid-\\\_r\_hu\\\_ .node .katex path{fill:#000;stroke:#000;stroke-width:1px;}#chatgpt-mermaid-\\\_r\_hu\\\_ .rough-node .label,#chatgpt-mermaid-\\\_r\_hu\\\_ .node .label,#chatgpt-mermaid-\\\_r\_hu\\\_ .image-shape .label,#chatgpt-mermaid-\\\_r\_hu\\\_ .icon-shape .label{text-align:center;}#chatgpt-mermaid-\\\_r\_hu\\\_ .node.clickable{cursor:pointer;}#chatgpt-mermaid-\\\_r\_hu\\\_ .root .anchor path{fill:rgb(175, 175, 175)!important;stroke-width:0;stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_hu\\\_ .arrowheadPath{fill:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_hu\\\_ .edgePath .path{stroke:rgb(175, 175, 175);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_hu\\\_ .flowchart-link{stroke:rgb(175, 175, 175);fill:none;}#chatgpt-mermaid-\\\_r\_hu\\\_ .edgeLabel{background-color:rgb(0, 0, 0);text-align:center;}#chatgpt-mermaid-\\\_r\_hu\\\_ .edgeLabel p{background-color:rgb(0, 0, 0);}#chatgpt-mermaid-\\\_r\_hu\\\_ .edgeLabel rect{opacity:0.5;background-color:rgb(0, 0, 0);fill:rgb(0, 0, 0);}#chatgpt-mermaid-\\\_r\_hu\\\_ .labelBkg{background-color:rgba(0, 0, 0, 0.5);}#chatgpt-mermaid-\\\_r\_hu\\\_ .cluster rect{fill:rgb(48, 48, 48);stroke:rgba(255, 255, 255, 0.15);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_hu\\\_ .cluster text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_hu\\\_ .cluster span{color:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_hu\\\_ div.mermaidTooltip{position:absolute;text-align:center;max-width:200px;padding:2px;font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:12px;background:rgb(48, 48, 48);border:1px solid rgba(255, 255, 255, 0.15);border-radius:2px;pointer-events:none;z-index:100;}#chatgpt-mermaid-\\\_r\_hu\\\_ .flowchartTitleText{text-anchor:middle;font-size:18px;fill:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_hu\\\_ rect.text{fill:none;stroke-width:0;}#chatgpt-mermaid-\\\_r\_hu\\\_ .icon-shape,#chatgpt-mermaid-\\\_r\_hu\\\_ .image-shape{background-color:rgb(0, 0, 0);text-align:center;}#chatgpt-mermaid-\\\_r\_hu\\\_ .icon-shape p,#chatgpt-mermaid-\\\_r\_hu\\\_ .image-shape p{background-color:rgb(0, 0, 0);padding:2px;}#chatgpt-mermaid-\\\_r\_hu\\\_ .icon-shape .label rect,#chatgpt-mermaid-\\\_r\_hu\\\_ .image-shape .label rect{opacity:0.5;background-color:rgb(0, 0, 0);fill:rgb(0, 0, 0);}#chatgpt-mermaid-\\\_r\_hu\\\_ .label-icon{display:inline-block;height:1em;overflow:visible;vertical-align:-0.125em;}#chatgpt-mermaid-\\\_r\_hu\\\_ .node .label-icon path{fill:currentColor;stroke:revert;stroke-width:revert;}#chatgpt-mermaid-\\\_r\_hu\\\_ .node .neo-node{stroke:rgb(31, 78, 148);}#chatgpt-mermaid-\\\_r\_hu\\\_ \[data-look="neo"].node rect,#chatgpt-mermaid-\\\_r\_hu\\\_ \[data-look="neo"].cluster rect,#chatgpt-mermaid-\\\_r\_hu\\\_ \[data-look="neo"].node polygon{stroke:url(#chatgpt-mermaid-\\\_r\_hu\\\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_hu\\\_ \[data-look="neo"].swimlane.cluster rect{filter:none;}#chatgpt-mermaid-\\\_r\_hu\\\_ \[data-look="neo"].node path{stroke:url(#chatgpt-mermaid-\\\_r\_hu\\\_-gradient);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_hu\\\_ \[data-look="neo"].node .outer-path{filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_hu\\\_ \[data-look="neo"].node .neo-line path{stroke:rgb(31, 78, 148);filter:none;}#chatgpt-mermaid-\\\_r\_hu\\\_ \[data-look="neo"].node circle{stroke:url(#chatgpt-mermaid-\\\_r\_hu\\\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_hu\\\_ \[data-look="neo"].node circle .state-start{fill:#000000;}#chatgpt-mermaid-\\\_r\_hu\\\_ \[data-look="neo"].icon-shape .icon{fill:url(#chatgpt-mermaid-\\\_r\_hu\\\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_hu\\\_ \[data-look="neo"].icon-shape .icon-neo path{stroke:url(#chatgpt-mermaid-\\\_r\_hu\\\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_hu\\\_ .node text{font-size:14px;font-weight:600;letter-spacing:normal;fill:rgb(153, 206, 255);}#chatgpt-mermaid-\\\_r\_hu\\\_ .edgeLabels text{font-size:13px;font-weight:600;letter-spacing:-0.08px;fill:rgb(153, 206, 255);}#chatgpt-mermaid-\\\_r\_hu\\\_ .node tspan\[font-weight="normal"],#chatgpt-mermaid-\\\_r\_hu\\\_ .edgeLabels tspan\[font-weight="normal"]{font-weight:600;}#chatgpt-mermaid-\\\_r\_hu\\\_ .edgeLabel .label rect{opacity:1;rx:13px;ry:13px;fill:rgb(0, 14, 26);stroke:rgb(26, 62, 95);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_hu\\\_ .node rect,#chatgpt-mermaid-\\\_r\_hu\\\_ .node circle,#chatgpt-mermaid-\\\_r\_hu\\\_ .node ellipse,#chatgpt-mermaid-\\\_r\_hu\\\_ .node polygon,#chatgpt-mermaid-\\\_r\_hu\\\_ .node path{fill:rgb(0, 40, 77);stroke:rgba(255, 255, 255, 0.1);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_hu\\\_ .node rect{rx:16px;ry:16px;}#chatgpt-mermaid-\\\_r\_hu\\\_ .mermaid-decision .label-container{fill:rgb(0, 14, 26);stroke:rgb(26, 62, 95);stroke-dasharray:2,2;}#chatgpt-mermaid-\\\_r\_hu\\\_ .edgePaths .flowchart-link{stroke:rgb(175, 175, 175);stroke-width:1px;stroke-linecap:round;stroke-linejoin:round;}#chatgpt-mermaid-\\\_r\_hu\\\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_hu\\\_ :root{--mermaid-font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";}Infrastructure LayerDomain LayerApplication LayerPresentation LayerFilesystem BackendsOS AdaptersSQLite RepositoryQuarantine StorageAegis CoreSecurity EngineRules EngineCleanup ProvidersScan OrchestratorAnalysis OrchestratorRecommendation OrchestratorCleanup OrchestratorReact + TypeScriptTauri Commands / Events



La capa de presentación nunca tendrá acceso directo al sistema de archivos.



React únicamente podrá solicitar operaciones a través de contratos definidos en Tauri.



\## \*\*3.2. Flujo de análisis\*\*



\\#chatgpt-mermaid-\\\_r\_i5\\\_{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;fill:rgb(237, 237, 237);}@keyframes edge-animation-frame{from{stroke-dashoffset:0;}}@keyframes dash{to{stroke-dashoffset:0;}}#chatgpt-mermaid-\\\_r\_i5\\\_ .edge-animation-slow{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 50s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\\\_r\_i5\\\_ .edge-animation-fast{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 20s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\\\_r\_i5\\\_ .error-icon{fill:rgb(48, 48, 48);}#chatgpt-mermaid-\\\_r\_i5\\\_ .error-text{fill:rgb(237, 237, 237);stroke:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_i5\\\_ .edge-thickness-normal{stroke-width:1px;}#chatgpt-mermaid-\\\_r\_i5\\\_ .edge-thickness-thick{stroke-width:3.5px;}#chatgpt-mermaid-\\\_r\_i5\\\_ .edge-pattern-solid{stroke-dasharray:0;}#chatgpt-mermaid-\\\_r\_i5\\\_ .edge-thickness-invisible{stroke-width:0;fill:none;}#chatgpt-mermaid-\\\_r\_i5\\\_ .edge-pattern-dashed{stroke-dasharray:3;}#chatgpt-mermaid-\\\_r\_i5\\\_ .edge-pattern-dotted{stroke-dasharray:2;}#chatgpt-mermaid-\\\_r\_i5\\\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_i5\\\_ .marker.cross{stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_i5\\\_ svg{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;}#chatgpt-mermaid-\\\_r\_i5\\\_ p{margin:0;}#chatgpt-mermaid-\\\_r\_i5\\\_ .label{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";color:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_i5\\\_ .cluster-label text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_i5\\\_ .cluster-label span{color:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_i5\\\_ .cluster-label span p{background-color:transparent;}#chatgpt-mermaid-\\\_r\_i5\\\_ .label text,#chatgpt-mermaid-\\\_r\_i5\\\_ span{fill:rgb(237, 237, 237);color:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_i5\\\_ .node rect,#chatgpt-mermaid-\\\_r\_i5\\\_ .node circle,#chatgpt-mermaid-\\\_r\_i5\\\_ .node ellipse,#chatgpt-mermaid-\\\_r\_i5\\\_ .node polygon,#chatgpt-mermaid-\\\_r\_i5\\\_ .node path{fill:rgb(9, 23, 44);stroke:rgb(31, 78, 148);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_i5\\\_ .rough-node .label text,#chatgpt-mermaid-\\\_r\_i5\\\_ .node .label text,#chatgpt-mermaid-\\\_r\_i5\\\_ .image-shape .label,#chatgpt-mermaid-\\\_r\_i5\\\_ .icon-shape .label{text-anchor:middle;}#chatgpt-mermaid-\\\_r\_i5\\\_ .node .katex path{fill:#000;stroke:#000;stroke-width:1px;}#chatgpt-mermaid-\\\_r\_i5\\\_ .rough-node .label,#chatgpt-mermaid-\\\_r\_i5\\\_ .node .label,#chatgpt-mermaid-\\\_r\_i5\\\_ .image-shape .label,#chatgpt-mermaid-\\\_r\_i5\\\_ .icon-shape .label{text-align:center;}#chatgpt-mermaid-\\\_r\_i5\\\_ .node.clickable{cursor:pointer;}#chatgpt-mermaid-\\\_r\_i5\\\_ .root .anchor path{fill:rgb(175, 175, 175)!important;stroke-width:0;stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_i5\\\_ .arrowheadPath{fill:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_i5\\\_ .edgePath .path{stroke:rgb(175, 175, 175);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_i5\\\_ .flowchart-link{stroke:rgb(175, 175, 175);fill:none;}#chatgpt-mermaid-\\\_r\_i5\\\_ .edgeLabel{background-color:rgb(0, 0, 0);text-align:center;}#chatgpt-mermaid-\\\_r\_i5\\\_ .edgeLabel p{background-color:rgb(0, 0, 0);}#chatgpt-mermaid-\\\_r\_i5\\\_ .edgeLabel rect{opacity:0.5;background-color:rgb(0, 0, 0);fill:rgb(0, 0, 0);}#chatgpt-mermaid-\\\_r\_i5\\\_ .labelBkg{background-color:rgba(0, 0, 0, 0.5);}#chatgpt-mermaid-\\\_r\_i5\\\_ .cluster rect{fill:rgb(48, 48, 48);stroke:rgba(255, 255, 255, 0.15);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_i5\\\_ .cluster text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_i5\\\_ .cluster span{color:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_i5\\\_ div.mermaidTooltip{position:absolute;text-align:center;max-width:200px;padding:2px;font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:12px;background:rgb(48, 48, 48);border:1px solid rgba(255, 255, 255, 0.15);border-radius:2px;pointer-events:none;z-index:100;}#chatgpt-mermaid-\\\_r\_i5\\\_ .flowchartTitleText{text-anchor:middle;font-size:18px;fill:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_i5\\\_ rect.text{fill:none;stroke-width:0;}#chatgpt-mermaid-\\\_r\_i5\\\_ .icon-shape,#chatgpt-mermaid-\\\_r\_i5\\\_ .image-shape{background-color:rgb(0, 0, 0);text-align:center;}#chatgpt-mermaid-\\\_r\_i5\\\_ .icon-shape p,#chatgpt-mermaid-\\\_r\_i5\\\_ .image-shape p{background-color:rgb(0, 0, 0);padding:2px;}#chatgpt-mermaid-\\\_r\_i5\\\_ .icon-shape .label rect,#chatgpt-mermaid-\\\_r\_i5\\\_ .image-shape .label rect{opacity:0.5;background-color:rgb(0, 0, 0);fill:rgb(0, 0, 0);}#chatgpt-mermaid-\\\_r\_i5\\\_ .label-icon{display:inline-block;height:1em;overflow:visible;vertical-align:-0.125em;}#chatgpt-mermaid-\\\_r\_i5\\\_ .node .label-icon path{fill:currentColor;stroke:revert;stroke-width:revert;}#chatgpt-mermaid-\\\_r\_i5\\\_ .node .neo-node{stroke:rgb(31, 78, 148);}#chatgpt-mermaid-\\\_r\_i5\\\_ \[data-look="neo"].node rect,#chatgpt-mermaid-\\\_r\_i5\\\_ \[data-look="neo"].cluster rect,#chatgpt-mermaid-\\\_r\_i5\\\_ \[data-look="neo"].node polygon{stroke:url(#chatgpt-mermaid-\\\_r\_i5\\\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_i5\\\_ \[data-look="neo"].swimlane.cluster rect{filter:none;}#chatgpt-mermaid-\\\_r\_i5\\\_ \[data-look="neo"].node path{stroke:url(#chatgpt-mermaid-\\\_r\_i5\\\_-gradient);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_i5\\\_ \[data-look="neo"].node .outer-path{filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_i5\\\_ \[data-look="neo"].node .neo-line path{stroke:rgb(31, 78, 148);filter:none;}#chatgpt-mermaid-\\\_r\_i5\\\_ \[data-look="neo"].node circle{stroke:url(#chatgpt-mermaid-\\\_r\_i5\\\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_i5\\\_ \[data-look="neo"].node circle .state-start{fill:#000000;}#chatgpt-mermaid-\\\_r\_i5\\\_ \[data-look="neo"].icon-shape .icon{fill:url(#chatgpt-mermaid-\\\_r\_i5\\\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_i5\\\_ \[data-look="neo"].icon-shape .icon-neo path{stroke:url(#chatgpt-mermaid-\\\_r\_i5\\\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_i5\\\_ .node text{font-size:14px;font-weight:600;letter-spacing:normal;fill:rgb(153, 206, 255);}#chatgpt-mermaid-\\\_r\_i5\\\_ .edgeLabels text{font-size:13px;font-weight:600;letter-spacing:-0.08px;fill:rgb(153, 206, 255);}#chatgpt-mermaid-\\\_r\_i5\\\_ .node tspan\[font-weight="normal"],#chatgpt-mermaid-\\\_r\_i5\\\_ .edgeLabels tspan\[font-weight="normal"]{font-weight:600;}#chatgpt-mermaid-\\\_r\_i5\\\_ .edgeLabel .label rect{opacity:1;rx:13px;ry:13px;fill:rgb(0, 14, 26);stroke:rgb(26, 62, 95);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_i5\\\_ .node rect,#chatgpt-mermaid-\\\_r\_i5\\\_ .node circle,#chatgpt-mermaid-\\\_r\_i5\\\_ .node ellipse,#chatgpt-mermaid-\\\_r\_i5\\\_ .node polygon,#chatgpt-mermaid-\\\_r\_i5\\\_ .node path{fill:rgb(0, 40, 77);stroke:rgba(255, 255, 255, 0.1);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_i5\\\_ .node rect{rx:16px;ry:16px;}#chatgpt-mermaid-\\\_r\_i5\\\_ .mermaid-decision .label-container{fill:rgb(0, 14, 26);stroke:rgb(26, 62, 95);stroke-dasharray:2,2;}#chatgpt-mermaid-\\\_r\_i5\\\_ .edgePaths .flowchart-link{stroke:rgb(175, 175, 175);stroke-width:1px;stroke-linecap:round;stroke-linejoin:round;}#chatgpt-mermaid-\\\_r\_i5\\\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_i5\\\_ :root{--mermaid-font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";}User selects scan locationValidate scan scopeCreate Scan JobFilesystem TraversalCollect MetadataBuild Directory TreeAnalyze File MetadataApplication DetectionRule EvaluationSecurity ClassificationRecommendation GenerationPersist ResultsPublish UI Events



El análisis debe poder ejecutarse sin que la interfaz se bloquee.



Se utilizarán tareas de trabajo, canales de eventos y cancelación cooperativa.



\## \*\*3.3. Flujo de limpieza\*\*



\\#chatgpt-mermaid-\\\_r\_ic\\\_{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;fill:rgb(237, 237, 237);}@keyframes edge-animation-frame{from{stroke-dashoffset:0;}}@keyframes dash{to{stroke-dashoffset:0;}}#chatgpt-mermaid-\\\_r\_ic\\\_ .edge-animation-slow{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 50s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\\\_r\_ic\\\_ .edge-animation-fast{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 20s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\\\_r\_ic\\\_ .error-icon{fill:rgb(48, 48, 48);}#chatgpt-mermaid-\\\_r\_ic\\\_ .error-text{fill:rgb(237, 237, 237);stroke:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_ic\\\_ .edge-thickness-normal{stroke-width:1px;}#chatgpt-mermaid-\\\_r\_ic\\\_ .edge-thickness-thick{stroke-width:3.5px;}#chatgpt-mermaid-\\\_r\_ic\\\_ .edge-pattern-solid{stroke-dasharray:0;}#chatgpt-mermaid-\\\_r\_ic\\\_ .edge-thickness-invisible{stroke-width:0;fill:none;}#chatgpt-mermaid-\\\_r\_ic\\\_ .edge-pattern-dashed{stroke-dasharray:3;}#chatgpt-mermaid-\\\_r\_ic\\\_ .edge-pattern-dotted{stroke-dasharray:2;}#chatgpt-mermaid-\\\_r\_ic\\\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_ic\\\_ .marker.cross{stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_ic\\\_ svg{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;}#chatgpt-mermaid-\\\_r\_ic\\\_ p{margin:0;}#chatgpt-mermaid-\\\_r\_ic\\\_ .label{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";color:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_ic\\\_ .cluster-label text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_ic\\\_ .cluster-label span{color:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_ic\\\_ .cluster-label span p{background-color:transparent;}#chatgpt-mermaid-\\\_r\_ic\\\_ .label text,#chatgpt-mermaid-\\\_r\_ic\\\_ span{fill:rgb(237, 237, 237);color:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_ic\\\_ .node rect,#chatgpt-mermaid-\\\_r\_ic\\\_ .node circle,#chatgpt-mermaid-\\\_r\_ic\\\_ .node ellipse,#chatgpt-mermaid-\\\_r\_ic\\\_ .node polygon,#chatgpt-mermaid-\\\_r\_ic\\\_ .node path{fill:rgb(9, 23, 44);stroke:rgb(31, 78, 148);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_ic\\\_ .rough-node .label text,#chatgpt-mermaid-\\\_r\_ic\\\_ .node .label text,#chatgpt-mermaid-\\\_r\_ic\\\_ .image-shape .label,#chatgpt-mermaid-\\\_r\_ic\\\_ .icon-shape .label{text-anchor:middle;}#chatgpt-mermaid-\\\_r\_ic\\\_ .node .katex path{fill:#000;stroke:#000;stroke-width:1px;}#chatgpt-mermaid-\\\_r\_ic\\\_ .rough-node .label,#chatgpt-mermaid-\\\_r\_ic\\\_ .node .label,#chatgpt-mermaid-\\\_r\_ic\\\_ .image-shape .label,#chatgpt-mermaid-\\\_r\_ic\\\_ .icon-shape .label{text-align:center;}#chatgpt-mermaid-\\\_r\_ic\\\_ .node.clickable{cursor:pointer;}#chatgpt-mermaid-\\\_r\_ic\\\_ .root .anchor path{fill:rgb(175, 175, 175)!important;stroke-width:0;stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_ic\\\_ .arrowheadPath{fill:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_ic\\\_ .edgePath .path{stroke:rgb(175, 175, 175);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_ic\\\_ .flowchart-link{stroke:rgb(175, 175, 175);fill:none;}#chatgpt-mermaid-\\\_r\_ic\\\_ .edgeLabel{background-color:rgb(0, 0, 0);text-align:center;}#chatgpt-mermaid-\\\_r\_ic\\\_ .edgeLabel p{background-color:rgb(0, 0, 0);}#chatgpt-mermaid-\\\_r\_ic\\\_ .edgeLabel rect{opacity:0.5;background-color:rgb(0, 0, 0);fill:rgb(0, 0, 0);}#chatgpt-mermaid-\\\_r\_ic\\\_ .labelBkg{background-color:rgba(0, 0, 0, 0.5);}#chatgpt-mermaid-\\\_r\_ic\\\_ .cluster rect{fill:rgb(48, 48, 48);stroke:rgba(255, 255, 255, 0.15);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_ic\\\_ .cluster text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_ic\\\_ .cluster span{color:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_ic\\\_ div.mermaidTooltip{position:absolute;text-align:center;max-width:200px;padding:2px;font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:12px;background:rgb(48, 48, 48);border:1px solid rgba(255, 255, 255, 0.15);border-radius:2px;pointer-events:none;z-index:100;}#chatgpt-mermaid-\\\_r\_ic\\\_ .flowchartTitleText{text-anchor:middle;font-size:18px;fill:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_ic\\\_ rect.text{fill:none;stroke-width:0;}#chatgpt-mermaid-\\\_r\_ic\\\_ .icon-shape,#chatgpt-mermaid-\\\_r\_ic\\\_ .image-shape{background-color:rgb(0, 0, 0);text-align:center;}#chatgpt-mermaid-\\\_r\_ic\\\_ .icon-shape p,#chatgpt-mermaid-\\\_r\_ic\\\_ .image-shape p{background-color:rgb(0, 0, 0);padding:2px;}#chatgpt-mermaid-\\\_r\_ic\\\_ .icon-shape .label rect,#chatgpt-mermaid-\\\_r\_ic\\\_ .image-shape .label rect{opacity:0.5;background-color:rgb(0, 0, 0);fill:rgb(0, 0, 0);}#chatgpt-mermaid-\\\_r\_ic\\\_ .label-icon{display:inline-block;height:1em;overflow:visible;vertical-align:-0.125em;}#chatgpt-mermaid-\\\_r\_ic\\\_ .node .label-icon path{fill:currentColor;stroke:revert;stroke-width:revert;}#chatgpt-mermaid-\\\_r\_ic\\\_ .node .neo-node{stroke:rgb(31, 78, 148);}#chatgpt-mermaid-\\\_r\_ic\\\_ \[data-look="neo"].node rect,#chatgpt-mermaid-\\\_r\_ic\\\_ \[data-look="neo"].cluster rect,#chatgpt-mermaid-\\\_r\_ic\\\_ \[data-look="neo"].node polygon{stroke:url(#chatgpt-mermaid-\\\_r\_ic\\\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_ic\\\_ \[data-look="neo"].swimlane.cluster rect{filter:none;}#chatgpt-mermaid-\\\_r\_ic\\\_ \[data-look="neo"].node path{stroke:url(#chatgpt-mermaid-\\\_r\_ic\\\_-gradient);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_ic\\\_ \[data-look="neo"].node .outer-path{filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_ic\\\_ \[data-look="neo"].node .neo-line path{stroke:rgb(31, 78, 148);filter:none;}#chatgpt-mermaid-\\\_r\_ic\\\_ \[data-look="neo"].node circle{stroke:url(#chatgpt-mermaid-\\\_r\_ic\\\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_ic\\\_ \[data-look="neo"].node circle .state-start{fill:#000000;}#chatgpt-mermaid-\\\_r\_ic\\\_ \[data-look="neo"].icon-shape .icon{fill:url(#chatgpt-mermaid-\\\_r\_ic\\\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_ic\\\_ \[data-look="neo"].icon-shape .icon-neo path{stroke:url(#chatgpt-mermaid-\\\_r\_ic\\\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_ic\\\_ .node text{font-size:14px;font-weight:600;letter-spacing:normal;fill:rgb(153, 206, 255);}#chatgpt-mermaid-\\\_r\_ic\\\_ .edgeLabels text{font-size:13px;font-weight:600;letter-spacing:-0.08px;fill:rgb(153, 206, 255);}#chatgpt-mermaid-\\\_r\_ic\\\_ .node tspan\[font-weight="normal"],#chatgpt-mermaid-\\\_r\_ic\\\_ .edgeLabels tspan\[font-weight="normal"]{font-weight:600;}#chatgpt-mermaid-\\\_r\_ic\\\_ .edgeLabel .label rect{opacity:1;rx:13px;ry:13px;fill:rgb(0, 14, 26);stroke:rgb(26, 62, 95);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_ic\\\_ .node rect,#chatgpt-mermaid-\\\_r\_ic\\\_ .node circle,#chatgpt-mermaid-\\\_r\_ic\\\_ .node ellipse,#chatgpt-mermaid-\\\_r\_ic\\\_ .node polygon,#chatgpt-mermaid-\\\_r\_ic\\\_ .node path{fill:rgb(0, 40, 77);stroke:rgba(255, 255, 255, 0.1);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_ic\\\_ .node rect{rx:16px;ry:16px;}#chatgpt-mermaid-\\\_r\_ic\\\_ .mermaid-decision .label-container{fill:rgb(0, 14, 26);stroke:rgb(26, 62, 95);stroke-dasharray:2,2;}#chatgpt-mermaid-\\\_r\_ic\\\_ .edgePaths .flowchart-link{stroke:rgb(175, 175, 175);stroke-width:1px;stroke-linecap:round;stroke-linejoin:round;}#chatgpt-mermaid-\\\_r\_ic\\\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_ic\\\_ :root{--mermaid-font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";}User selects recommendationsBuild Cleanup PlanPreview and ExplainUser confirms?Cancel PlanRevalidate SecurityPolicy allows operation?Reject and AuditExecute ProviderCleanup strategyMove to QuarantineControlled DeletionVerify ResultWrite Audit RecordUpdate Storage StatisticsNoYesNoYesQuarantineDirect



\# \*\*4. Arquitectura de seguridad\*\*



Esta será la parte más importante de Aegis.



Quiero establecer una diferencia fundamental entre un limpiador convencional y Aegis:



\*\*Aegis no tendrá una función genérica de eliminación de archivos. Tendrá un conjunto limitado de operaciones autorizadas por políticas de limpieza.\*\*



Esto cambia completamente cómo debemos diseñarlo.



\## \*\*4.1. Modelo de seguridad\*\*



La arquitectura tendrá cinco capas independientes.



\*\*Layer 1 — Scope Control\*\*



Determina qué unidades y directorios puede analizar y cuáles están fuera del alcance.



\*\*Layer 2 — Protection Registry\*\*



Identifica ubicaciones y componentes protegidos del sistema.



\*\*Layer 3 — Rule Authorization\*\*



Solo permite operaciones registradas en reglas de limpieza.



\*\*Layer 4 — Runtime Validation\*\*



Comprueba nuevamente la identidad, ubicación y estado del objetivo antes de actuar.



\*\*Layer 5 — Execution Audit\*\*



Registra las operaciones, resultados y posibles errores.



Todas las capas serán obligatorias.



\## \*\*4.2. Protección del sistema operativo\*\*



No utilizaría una única lista de directorios prohibidos.



Implementaría un sistema compuesto por:



\*\*A. Protected Locations\*\*



Ubicaciones conocidas que no deben ser modificadas.



Windows:



```

Windows/

Program Files/

Program Files (x86)/

ProgramData/Microsoft/

System Volume Information/

$Recycle.Bin/

Recovery/

```



Linux:



```

/boot/

/boot/efi/

/bin/

/sbin/

/lib/

/lib64/

/usr/

/etc/

/dev/

/proc/

/sys/

/root/

/var/lib/

/var/log/journal/

```



Estas son ubicaciones iniciales, no una lista exhaustiva ni una política para bloquear indiscriminadamente todos sus contenidos.



\*\*B. Protected Components\*\*



Elementos identificados por su función:



\- Drivers.

\- Archivos de arranque.

\- Bibliotecas del sistema.

\- Componentes de actualización.

\- Archivos de recuperación.

\- Configuraciones críticas.

\- Bases de datos de servicios.

\- Componentes del gestor de paquetes.

\- Archivos de aplicaciones que no se puedan regenerar.



\*\*C. Protected Metadata\*\*



Información del sistema de archivos:



\- Atributos especiales.

\- Propietarios.

\- Permisos.

\- ACL.

\- Identificadores de archivos.

\- Reparse points.

\- Enlaces simbólicos.

\- Puntos de montaje.



\*\*D. Unknown Files\*\*



Cualquier archivo que no pueda clasificarse suficientemente será considerado no eliminable.



Esta última regla es especialmente importante.



No existe un método universal que permita conocer con certeza absoluta si cada archivo de un sistema operativo es prescindible. Por eso, la garantía de Aegis no debe depender de reconocer todos los archivos peligrosos, sino de que \*\*ningún archivo pueda eliminarse sin pertenecer a una categoría explícitamente autorizada\*\*.



\## \*\*4.3. Modelo de autorización\*\*



Cada operación necesitará cumplir estas condiciones:



\\\\\[ CanCleanup = ScopeValid \\land NotProtected \\land RuleAuthorized \\land IdentityVerified \\land ConditionsSatisfied \\\\]



Si una condición falla, la operación será rechazada.



Implementaría una jerarquía de políticas:



| Prioridad | Política               | Resultado                          |

| --------- | ---------------------- | ---------------------------------- |

| 1         | Explicit Forbidden     | Denegar                            |

| 2         | Protected System Data  | Denegar                            |

| 3         | Outside Selected Scope | Denegar                            |

| 4         | Unknown / Unclassified | Denegar                            |

| 5         | Conditional Rule       | Validar condiciones                |

| 6         | Explicit Safe Rule     | Autorizar si pasa las validaciones |



Las denegaciones siempre tendrán precedencia sobre las autorizaciones.



\### \*\*Política inmutable desde la interfaz\*\*



El usuario podrá seleccionar directorios de análisis y configurar categorías de limpieza.



No podrá desactivar las protecciones fundamentales del sistema.



Tampoco podrá crear desde la interfaz una regla que convierta un archivo arbitrario en limpiable.



Esto evita que un error de configuración desactive accidentalmente las garantías principales.



\## \*\*4.4. Protección frente a enlaces y cambios de rutas\*\*



Uno de los errores más peligrosos sería validar:



```

C:\\Users\\User\\AppData\\Local\\Example\\Cache

```



y posteriormente eliminar utilizando la misma cadena de texto, sin comprobar si el destino cambió.



Implementaría:



\- Resolución y validación de rutas.

\- Comprobación de identidad del archivo.

\- Detección de symlinks.

\- Detección de junctions y reparse points en Windows.

\- Protección contra escapes del directorio autorizado.

\- Verificación de identidad inmediatamente antes de la operación.

\- Manejo de enlaces duros.

\- Detección de cambios entre análisis y limpieza.



En Windows utilizaría handles y APIs nativas para validar el objeto real.



En Linux utilizaría operaciones relativas a descriptores de directorio, como `openat` y mecanismos equivalentes de resolución segura, evitando depender únicamente de rutas absolutas.



Los directorios de cuarentena también deberán estar protegidos contra enlaces que permitan sacar los datos del área autorizada.



\## \*\*4.5. Separación de privilegios\*\*



No ejecutaría toda la aplicación como administrador o root.



La aplicación tendrá dos niveles:



\*\*Normal Mode\*\*



Predeterminado



\- Análisis de archivos accesibles.

\- Clasificación.

\- Recomendaciones.

\- Limpieza dentro de directorios autorizados.

\- Cuarentena del usuario.



&#x20; \*\*Elevated Operations\*\*



Bajo demanda



\- Operaciones que requieren permisos adicionales.

\- Acceso a directorios protegidos para análisis de solo lectura.

\- Limpieza de ubicaciones especiales mediante proveedores expresamente autorizados.



En la primera versión no implementaría un servicio privilegiado permanente.



Las operaciones privilegiadas que realmente sean necesarias se realizarán mediante mecanismos nativos del sistema y con autorización puntual.



En Linux se evitará ejecutar la interfaz completa como root. En Windows se evitará iniciar toda la aplicación con privilegios administrativos.



\## \*\*4.6. Seguridad de la cuarentena\*\*



La cuarentena será un mecanismo de protección, no una forma de evitar las validaciones.



Características:



\- Manifiesto de operaciones.

\- Identificación de archivos.

\- Hash cuando corresponda.

\- Fecha de traslado.

\- Ruta de origen.

\- Ruta de destino.

\- Motivo de la operación.

\- Restauración.

\- Política de retención configurable.

\- Protección de permisos.



La ubicación recomendada:



Windows:



```

%LOCALAPPDATA%/Aegis/Quarantine/

```



Linux:



```

$XDG\_DATA\_HOME/aegis/quarantine/

```



No se deben mover archivos entre sistemas de archivos y asumir que la operación es atómica. Cuando no sea posible un movimiento seguro, Aegis deberá rechazar la cuarentena o utilizar un procedimiento específico que verifique la copia antes de retirar el original.



\## \*\*4.7. Threat Model\*\*



| Amenaza                               | Mitigación                                              |

| ------------------------------------- | ------------------------------------------------------- |

| Eliminar archivos del sistema         | Allowlist de limpiadores + protección                   |

| Eliminar archivos personales          | No existe operación genérica de eliminación             |

| Symlink hacia una ubicación protegida | Validación de identidad y resolución segura             |

| Archivo cambiado después del análisis | Revalidación antes de actuar                            |

| Regla incorrecta                      | Tests, versionado y revisión                            |

| Proceso interrumpido                  | Operaciones transaccionales y recuperación              |

| Aplicación bloqueada                  | Detección y omisión segura                              |

| Permisos insuficientes                | Rechazo sin intentar elevar privilegios automáticamente |

| Manipulación de la cuarentena         | ACL/permisos restrictivos y manifiestos                 |

| Base de datos dañada                  | Recuperación y auditoría independiente                  |



\*\*Criterio de aceptación de seguridad:\*\* ningún caso de prueba podrá demostrar una eliminación de un objetivo prohibido, incluso si existe un error en una regla individual de un proveedor.



\# \*\*5. Arquitectura interna de Rust\*\*



Propongo un workspace Cargo con crates separados por responsabilidad.



No recomiendo crear decenas de microcrates pequeños desde el principio. Cada crate debe representar un límite arquitectónico real.



\## \*\*5.1. Estructura definitiva\*\*



```



aegis/

│

├── Cargo.toml

├── Cargo.lock

├── rust-toolchain.toml

├── .cargo/

│   └── config.toml

│

├── apps/

│   └── desktop/

│       ├── frontend/

│       │   ├── src/

│       │   │   ├── app/

│       │   │   ├── components/

│       │   │   ├── features/

│       │   │   │   ├── dashboard/

│       │   │   │   ├── analyzer/

│       │   │   │   ├── recommendations/

│       │   │   │   ├── cleanup/

│       │   │   │   ├── applications/

│       │   │   │   ├── duplicates/

│       │   │   │   ├── insights/

│       │   │   │   └── settings/

│       │   │   ├── hooks/

│       │   │   ├── lib/

│       │   │   ├── stores/

│       │   │   └── types/

│       │   ├── src-tauri/

│       │   │   ├── capabilities/

│       │   │   ├── permissions/

│       │   │   ├── src/

│       │   │   │   ├── commands/

│       │   │   │   ├── events/

│       │   │   │   ├── state/

│       │   │   │   └── main.rs

│       │   │   ├── tauri.conf.json

│       │   │   └── Cargo.toml

│       │   └── package.json

│

├── crates/

│   ├── aegis-core/

│   ├── aegis-scanner/

│   ├── aegis-filesystem/

│   ├── aegis-analyzer/

│   ├── aegis-rules/

│   ├── aegis-security/

│   ├── aegis-cleaner/

│   ├── aegis-providers/

│   ├── aegis-storage/

│   ├── aegis-platform/

│   ├── aegis-application/

│   └── aegis-testkit/

│

├── rules/

│   ├── common/

│   ├── windows/

│   └── linux/

│

├── assets/

│   ├── icons/

│   └── branding/

│

├── tests/

│   ├── integration/

│   ├── security/

│   ├── performance/

│   └── fixtures/

│

├── docs/

│   ├── architecture/

│   ├── adr/

│   ├── security/

│   ├── api/

│   └── development/

│

└── scripts/

&#x20;   ├── build/

&#x20;   ├── test/

&#x20;   └── release/



```



\## \*\*5.2. Responsabilidad de cada crate\*\*



| Crate               | Responsabilidad                          |

| ------------------- | ---------------------------------------- |

| `aegis-core`        | Tipos, entidades y contratos compartidos |

| `aegis-scanner`     | Orquestación del escaneo                 |

| `aegis-filesystem`  | Abstracción de sistemas de archivos      |

| `aegis-analyzer`    | Clasificación y análisis                 |

| `aegis-rules`       | Motor determinista de reglas             |

| `aegis-security`    | Políticas y autorización                 |

| `aegis-cleaner`     | Ejecución y cuarentena                   |

| `aegis-providers`   | Limpiadores especializados               |

| `aegis-storage`     | SQLite y persistencia                    |

| `aegis-platform`    | Integraciones nativas Windows/Linux      |

| `aegis-application` | Casos de uso y coordinación              |

| `aegis-testkit`     | Fixtures y utilidades de pruebas         |



\### \*\*Dependencias permitidas\*\*



```

aegis-core

&#x20;   ↑

&#x20;   ├── aegis-filesystem

&#x20;   ├── aegis-platform

&#x20;   ├── aegis-storage

&#x20;   ├── aegis-scanner

&#x20;   ├── aegis-analyzer

&#x20;   ├── aegis-rules

&#x20;   └── aegis-security



aegis-scanner + aegis-filesystem

&#x20;   ↓

aegis-analyzer

&#x20;   ↓

aegis-rules + aegis-security

&#x20;   ↓

aegis-providers

&#x20;   ↓

aegis-cleaner

&#x20;   ↓

aegis-application

&#x20;   ↓

Tauri

```



La dirección exacta de dependencias debe respetar un principio: `aegis-core` no dependerá de crates de infraestructura ni de la interfaz.



El limpiador tampoco dependerá de React, Tauri o SQLite directamente. Recibirá interfaces de autorización y persistencia mediante traits.



\# \*\*6. Contratos internos\*\*



Esta sección define cómo se comunicarán los módulos.



Los contratos deben diseñarse antes de implementar las funcionalidades, porque serán los límites que permitirán desarrollar cada módulo independientemente.



\## \*\*6.1. Entidades principales\*\*



Los identificadores internos serán UUID.



Entidades fundamentales:



| Entidad            | Propósito                            |

| ------------------ | ------------------------------------ |

| `ScanJob`          | Ejecución de un análisis             |

| `ScanScope`        | Directorios y unidades seleccionados |

| `FileEntry`        | Archivo analizado                    |

| `DirectoryEntry`   | Directorio analizado                 |

| `Application`      | Aplicación identificada              |

| `CleanupRule`      | Regla de limpieza                    |

| `CleanupCandidate` | Elemento potencialmente limpiable    |

| `Recommendation`   | Recomendación presentada             |

| `CleanupPlan`      | Plan de operaciones aprobado         |

| `CleanupOperation` | Operación individual                 |

| `QuarantineEntry`  | Elemento puesto en cuarentena        |

| `AuditRecord`      | Registro de actividad                |



\## \*\*6.2. Contratos de tipos\*\*



El siguiente código es una propuesta inicial de contratos Rust. Los comentarios están en inglés para mantener una documentación consistente en el código.



```



use serde::{Deserialize, Serialize};

use uuid::Uuid;



/// Identifies a filesystem scanning session.

\#\[derive(Debug, Clone, Serialize, Deserialize)]

pub struct ScanJob {

&#x20;   pub id: Uuid,

&#x20;   pub scope: ScanScope,

&#x20;   pub mode: ScanMode,

&#x20;   pub status: ScanStatus,

}



/// Defines the exact locations selected by the user.

\#\[derive(Debug, Clone, Serialize, Deserialize)]

pub struct ScanScope {

&#x20;   pub roots: Vec<ScanRoot>,

&#x20;   pub follow\_symlinks: bool,

&#x20;   pub include\_hidden: bool,

}



/// Represents a selected filesystem root.

\#\[derive(Debug, Clone, Serialize, Deserialize)]

pub struct ScanRoot {

&#x20;   pub path: String,

&#x20;   pub recursive: bool,

}



/// Available scanning strategies.

\#\[derive(Debug, Clone, Copy, Serialize, Deserialize)]

pub enum ScanMode {

&#x20;   Quick,

&#x20;   Full,

&#x20;   Deep,

&#x20;   Incremental,

&#x20;   Targeted,

}



/// Tracks the lifecycle of a scanning session.

\#\[derive(Debug, Clone, Copy, Serialize, Deserialize)]

pub enum ScanStatus {

&#x20;   Pending,

&#x20;   Running,

&#x20;   Cancelling,

&#x20;   Completed,

&#x20;   Cancelled,

&#x20;   Failed,

}



/// Describes a scanned filesystem entry.

\#\[derive(Debug, Clone, Serialize, Deserialize)]

pub struct FileEntry {

&#x20;   pub id: Uuid,

&#x20;   pub path: String,

&#x20;   pub name: String,

&#x20;   pub extension: Option<String>,

&#x20;   pub logical\_size: u64,

&#x20;   pub allocated\_size: Option<u64>,

&#x20;   pub modified\_at: Option<i64>,

&#x20;   pub file\_identity: Option<FileIdentity>,

&#x20;   pub classification: FileClassification,

}



/// Identifies a filesystem object independently of its path.

\#\[derive(Debug, Clone, Serialize, Deserialize)]

pub struct FileIdentity {

&#x20;   pub volume\_id: String,

&#x20;   pub object\_id: String,

}



/// Describes the classification of a file.

\#\[derive(Debug, Clone, Copy, Serialize, Deserialize)]

pub enum FileClassification {

&#x20;   System,

&#x20;   Application,

&#x20;   Cache,

&#x20;   Temporary,

&#x20;   Development,

&#x20;   Personal,

&#x20;   Unknown,

}



```



Un detalle: las rutas no deben ser la identidad principal de un archivo. Se necesitan identificadores nativos de archivo y volumen cuando el sistema operativo los proporcione.



Además, los modelos persistidos y los modelos utilizados para autorizar operaciones deben estar separados. Una fila de SQLite nunca debe considerarse una autorización válida.



\## \*\*6.3. Contrato de seguridad\*\*



```



use async\_trait::async\_trait;

use uuid::Uuid;



/// Defines the result of a cleanup authorization request.

\#\[derive(Debug, Clone)]

pub enum AuthorizationDecision {

&#x20;   Allowed {

&#x20;       rule\_id: String,

&#x20;       policy\_version: u32,

&#x20;   },

&#x20;   Denied {

&#x20;       reason: DenialReason,

&#x20;   },

}



/// Explains why a cleanup operation was rejected.

\#\[derive(Debug, Clone)]

pub enum DenialReason {

&#x20;   OutsideScope,

&#x20;   ProtectedLocation,

&#x20;   ForbiddenTarget,

&#x20;   UnknownClassification,

&#x20;   MissingRule,

&#x20;   IdentityChanged,

&#x20;   UnsupportedFilesystem,

&#x20;   InvalidCleanupMethod,

&#x20;   ValidationFailed,

}



/// Contains the information required to validate a target.

pub struct AuthorizationRequest {

&#x20;   pub candidate\_id: Uuid,

&#x20;   pub rule\_id: String,

&#x20;   pub expected\_identity: Option<FileIdentity>,

&#x20;   pub scope\_id: Uuid,

}



/// Provides the mandatory security authorization boundary.

\#\[async\_trait]

pub trait SecurityAuthorizer: Send + Sync {

&#x20;   async fn authorize(

&#x20;       \&self,

&#x20;       request: AuthorizationRequest,

&#x20;   ) -> AuthorizationDecision;

}



```



En producción, el resultado `Allowed` deberá estar asociado a un permiso de ejecución de vida corta, no ser una autorización reutilizable indefinidamente.



El `Cleanup Executor` tendrá que validar de nuevo el objeto real.



\## \*\*6.4. Contrato del motor de reglas\*\*



```



use serde::{Deserialize, Serialize};



/// Defines the conditions required to classify a cleanup candidate.

\#\[derive(Debug, Clone, Serialize, Deserialize)]

pub struct CleanupRule {

&#x20;   pub id: String,

&#x20;   pub version: u32,

&#x20;   pub provider\_id: String,

&#x20;   pub name: String,

&#x20;   pub platform: Platform,

&#x20;   pub enabled: bool,

&#x20;   pub conditions: Vec<RuleCondition>,

&#x20;   pub cleanup\_method: CleanupMethod,

&#x20;   pub risk: RiskLevel,

}



/// Describes supported operating systems.

\#\[derive(Debug, Clone, Copy, Serialize, Deserialize)]

pub enum Platform {

&#x20;   Windows,

&#x20;   Linux,

&#x20;   CrossPlatform,

}



/// Defines deterministic rule conditions.

\#\[derive(Debug, Clone, Serialize, Deserialize)]

pub enum RuleCondition {

&#x20;   KnownLocation { pattern: String },

&#x20;   ApplicationInstalled { application\_id: String },

&#x20;   ApplicationUninstalled { application\_id: String },

&#x20;   FileExtension { extensions: Vec<String> },

&#x20;   MinimumAgeDays { days: u32 },

&#x20;   MaximumSize { bytes: u64 },

&#x20;   ContentSignature { signature\_id: String },

}



/// Defines an explicitly authorized cleanup method.

\#\[derive(Debug, Clone, Copy, Serialize, Deserialize)]

pub enum CleanupMethod {

&#x20;   Quarantine,

&#x20;   DirectDelete,

&#x20;   ProviderManaged,

}



/// Describes the risk associated with a cleanup operation.

\#\[derive(Debug, Clone, Copy, Serialize, Deserialize)]

pub enum RiskLevel {

&#x20;   Low,

&#x20;   Medium,

&#x20;   High,

}



```



Las condiciones de este ejemplo son una representación del contrato. La validación de ubicaciones debe utilizar rutas nativas y patrones controlados, no coincidencias de texto inseguras.



Las reglas no podrán autorizar por sí solas una operación: necesitarán pasar por `aegis-security`.



\## \*\*6.5. Contrato de proveedores\*\*



```



use async\_trait::async\_trait;



/// Defines the interface implemented by cleanup providers.

\#\[async\_trait]

pub trait CleanupProvider: Send + Sync {

&#x20;   /// Returns the provider identifier.

&#x20;   fn id(\&self) -> \&'static str;



&#x20;   /// Returns the provider metadata.

&#x20;   fn metadata(\&self) -> ProviderMetadata;



&#x20;   /// Discovers cleanup candidates without modifying files.

&#x20;   async fn discover(

&#x20;       \&self,

&#x20;       context: \&ProviderContext,

&#x20;   ) -> Result<Vec<CleanupCandidate>, ProviderError>;



&#x20;   /// Describes the expected effects of a cleanup operation.

&#x20;   async fn preview(

&#x20;       \&self,

&#x20;       candidate: \&CleanupCandidate,

&#x20;   ) -> Result<CleanupPreview, ProviderError>;



&#x20;   /// Executes an already authorized cleanup operation.

&#x20;   async fn execute(

&#x20;       \&self,

&#x20;       operation: AuthorizedOperation,

&#x20;   ) -> Result<CleanupResult, ProviderError>;

}



/// Describes a cleanup provider.

\#\[derive(Debug, Clone)]

pub struct ProviderMetadata {

&#x20;   pub id: String,

&#x20;   pub name: String,

&#x20;   pub version: String,

&#x20;   pub supported\_platforms: Vec<Platform>,

}



/// Represents a discovered cleanup opportunity.

\#\[derive(Debug, Clone)]

pub struct CleanupCandidate {

&#x20;   pub id: uuid::Uuid,

&#x20;   pub rule\_id: String,

&#x20;   pub path: String,

&#x20;   pub size: u64,

&#x20;   pub risk: RiskLevel,

}



/// Contains the expected cleanup impact.

\#\[derive(Debug, Clone)]

pub struct CleanupPreview {

&#x20;   pub candidate\_id: uuid::Uuid,

&#x20;   pub estimated\_reclaimable\_bytes: u64,

&#x20;   pub method: CleanupMethod,

&#x20;   pub warnings: Vec<String>,

}



```



`AuthorizedOperation` deberá ser un tipo controlado por el módulo de seguridad, con construcción privada fuera de este módulo. No se permitirá que un proveedor fabrique autorizaciones.



Además, un proveedor no podrá ejecutar una operación utilizando únicamente una ruta que reciba desde React.



\## \*\*6.6. Contrato del limpiador\*\*



El limpiador tendrá tres responsabilidades:



\- Crear planes.

\- Ejecutar planes autorizados.

\- Restaurar operaciones recuperables.



Estados:



```

DRAFT

&#x20; ↓

PREVIEWED

&#x20; ↓

CONFIRMED

&#x20; ↓

VALIDATING

&#x20; ↓

EXECUTING

&#x20; ├── COMPLETED

&#x20; ├── PARTIALLY\_COMPLETED

&#x20; ├── FAILED

&#x20; └── CANCELLED

```



Cada operación individual tendrá su propio estado.



Un plan parcialmente ejecutado no debe presentarse como una limpieza exitosa completa.



\## \*\*6.7. Contrato de eventos\*\*



El frontend recibirá eventos tipados:



| Evento                  | Contenido                   |

| ----------------------- | --------------------------- |

| `scan:started`          | Identificador del análisis  |

| `scan:progress`         | Progreso y estadísticas     |

| `scan:entry\_found`      | Nuevo elemento              |

| `scan:completed`        | Resultado final             |

| `scan:cancelled`        | Cancelación                 |

| `recommendations:ready` | Recomendaciones disponibles |

| `cleanup:started`       | Plan iniciado               |

| `cleanup:operation`     | Estado de una operación     |

| `cleanup:completed`     | Resultado de la limpieza    |

| `cleanup:failed`        | Error                       |

| `quarantine:restored`   | Restauración realizada      |



Los eventos deben tener un identificador de trabajo, secuencia y versión del contrato.



No enviaría cada archivo encontrado individualmente al frontend durante un análisis grande. Utilizaría lotes para reducir la sobrecarga IPC.



\# \*\*7. Persistencia y modelo de datos\*\*



Utilizaría SQLite con migraciones versionadas.



No almacenaría todos los archivos del disco de manera indefinida. Esto podría hacer que la propia base de datos de Aegis se convirtiera en un problema de almacenamiento.



\## \*\*7.1. Tablas principales\*\*



| Tabla                   | Contenido                    |

| ----------------------- | ---------------------------- |

| `scan\_jobs`             | Historial de análisis        |

| `scan\_roots`            | Ubicaciones analizadas       |

| `filesystem\_entries`    | Metadatos recopilados        |

| `applications`          | Aplicaciones detectadas      |

| `application\_locations` | Directorios asociados        |

| `cleanup\_rules`         | Versiones de reglas          |

| `cleanup\_candidates`    | Candidatos identificados     |

| `recommendations`       | Recomendaciones              |

| `cleanup\_plans`         | Planes de limpieza           |

| `cleanup\_operations`    | Operaciones individuales     |

| `quarantine\_entries`    | Elementos en cuarentena      |

| `audit\_records`         | Registro de operaciones      |

| `storage\_snapshots`     | Evolución del almacenamiento |

| `settings`              | Configuración                |



\## \*\*7.2. Política de almacenamiento\*\*



Separaría los datos en tres grupos:



\*\*Persistentes:\*\*



\- Configuración.

\- Reglas.

\- Historial de limpieza.

\- Cuarentena.

\- Aplicaciones identificadas.



\*\*Temporales:\*\*



\- Resultados intermedios de análisis.

\- Metadatos de escaneo.

\- Índices temporales.



\*\*Históricos:\*\*



\- Snapshots.

\- Estadísticas agregadas.

\- Evolución de carpetas.



El usuario podrá configurar la retención del historial.



\## \*\*7.3. Ubicaciones\*\*



Windows:



```

%LOCALAPPDATA%/Aegis/

├── aegis.db

├── logs/

├── cache/

├── quarantine/

└── backups/

```



Linux:



```

$XDG\_DATA\_HOME/aegis/

├── aegis.db

├── logs/

├── cache/

├── quarantine/

└── backups/

```



Las carpetas de datos de Aegis tendrán permisos restrictivos.



\# \*\*8. Decisiones arquitectónicas (ADR)\*\*



Los ADR documentarán las decisiones que condicionan el diseño del producto.



Utilizaría numeración consecutiva y estados `Accepted`, `Proposed` o `Superseded`.



| ADR     | Decisión                                    | Estado   |

| ------- | ------------------------------------------- | -------- |

| ADR-001 | Rust como lenguaje principal                | Accepted |

| ADR-002 | Tauri 2 + React + TypeScript                | Accepted |

| ADR-003 | Arquitectura modular por crates             | Accepted |

| ADR-004 | Windows y Linux como plataformas iniciales  | Accepted |

| ADR-005 | Motor determinista de reglas                | Accepted |

| ADR-006 | Arquitectura de seguridad Fail-Closed       | Accepted |

| ADR-007 | Separación Scanner / Cleaner                | Accepted |

| ADR-008 | SQLite como almacenamiento local            | Accepted |

| ADR-009 | Sistema de proveedores de limpieza          | Accepted |

| ADR-010 | Cuarentena y eliminación directa controlada | Accepted |

| ADR-011 | Análisis paralelo y asíncrono               | Accepted |

| ADR-012 | Abstracción multiplataforma de filesystem   | Accepted |

| ADR-013 | Escaneo incremental                         | Proposed |

| ADR-014 | Backend NTFS optimizado                     | Proposed |

| ADR-015 | Plugins externos                            | Deferred |



\## \*\*ADR-001 — Rust como lenguaje principal\*\*



\*\*Contexto:\*\* necesitamos rendimiento, seguridad de memoria, concurrencia y acceso a APIs nativas.



\*\*Decisión:\*\* Rust será responsable de toda la lógica principal.



\*\*Consecuencias:\*\*



\- Mayor control de recursos.

\- Buen rendimiento.

\- Menor dependencia de runtimes externos.

\- Mayor complejidad inicial de implementación.

\- Necesidad de establecer contratos claros con TypeScript.



\## \*\*ADR-002 — Tauri 2 + React\*\*



\*\*Contexto:\*\* se necesita una interfaz moderna, con gráficos interactivos y una experiencia de escritorio.



\*\*Decisión:\*\* Tauri 2 como framework de escritorio y React + TypeScript como frontend.



\*\*Consecuencias:\*\*



\- Reutilización de conocimientos de desarrollo web.

\- Integración nativa con Rust.

\- Menor consumo potencial que soluciones basadas en Electron.

\- Necesidad de controlar estrictamente permisos IPC.



\## \*\*ADR-003 — Workspace modular\*\*



\*\*Contexto:\*\* el proyecto tiene responsabilidades técnicas diferentes y un núcleo de seguridad crítico.



\*\*Decisión:\*\* separar las responsabilidades en crates.



\*\*Consecuencias:\*\*



\- Tests independientes.

\- Menor acoplamiento.

\- Posibilidad de reutilizar componentes.

\- Mayor trabajo inicial de integración.



\## \*\*ADR-004 — Windows y Linux\*\*



\*\*Contexto:\*\* el producto debe ser multiplataforma sin perder acceso a funcionalidades específicas de cada sistema.



\*\*Decisión:\*\* abstraer las operaciones comunes y mantener implementaciones nativas.



\*\*Consecuencias:\*\*



\- No se puede asumir que NTFS, ext4, Btrfs y otros sistemas de archivos ofrecen las mismas propiedades.

\- Las operaciones específicas deben declarar sus capacidades.

\- La protección del sistema requiere políticas diferentes por plataforma.



\## \*\*ADR-005 — Rules-based intelligence\*\*



\*\*Contexto:\*\* la seguridad de la limpieza no debe depender de predicciones probabilísticas.



\*\*Decisión:\*\* usar reglas deterministas y evidencias verificables.



\*\*Consecuencias:\*\*



\- Resultados reproducibles.

\- Explicaciones transparentes.

\- Reglas versionadas.

\- Mayor trabajo en la creación y mantenimiento del catálogo.



\## \*\*ADR-006 — Fail-Closed\*\*



\*\*Contexto:\*\* una recomendación equivocada puede causar daños importantes.



\*\*Decisión:\*\* si no se demuestra que un archivo es limpiable, no se elimina.



\*\*Consecuencias:\*\*



\- Algunos archivos permanecerán sin limpiar.

\- Se reduce el riesgo de falsos positivos peligrosos.

\- Los proveedores necesitan reglas estrictas.



\## \*\*ADR-007 — Scanner y Cleaner independientes\*\*



\*\*Contexto:\*\* un error en el análisis no debe convertirse directamente en una eliminación.



\*\*Decisión:\*\* separación completa de responsabilidades y permisos.



\*\*Consecuencias:\*\*



\- El scanner no tiene autoridad de eliminación.

\- El cleaner necesita autorización independiente.

\- Las operaciones requieren validación en tiempo de ejecución.



\## \*\*ADR-008 — SQLite\*\*



\*\*Contexto:\*\* Aegis es una herramienta personal y no necesita servicios externos.



\*\*Decisión:\*\* SQLite para persistencia local.



\*\*Consecuencias:\*\*



\- Fácil distribución.

\- No necesita servidor.

\- Migraciones y políticas de retención obligatorias.



\## \*\*ADR-009 — Cleanup Providers\*\*



\*\*Contexto:\*\* cada aplicación almacena datos de forma diferente.



\*\*Decisión:\*\* sistema de proveedores especializados.



\*\*Consecuencias:\*\*



\- Nuevos limpiadores sin modificar el motor principal.

\- Contratos estables.

\- Validación de seguridad obligatoria para cada proveedor.



\## \*\*ADR-010 — Both Cleanup Strategies\*\*



\*\*Contexto:\*\* algunos archivos deben eliminarse directamente y otros pueden recuperarse mediante cuarentena.



\*\*Decisión:\*\* admitir ambos métodos, pero asignados explícitamente por reglas.



\*\*Consecuencias:\*\*



\- Cachés regenerables pueden utilizar eliminación directa.

\- Datos recuperables pueden utilizar cuarentena.

\- Nunca se permitirá elegir libremente el método para cualquier archivo.



\## \*\*ADR-011 — Concurrencia\*\*



\*\*Contexto:\*\* recorrer millones de archivos requiere procesamiento concurrente.



\*\*Decisión:\*\* Tokio para coordinación asíncrona y Rayon para procesamiento paralelo de CPU, donde aporte beneficios medibles.



\*\*Consecuencias:\*\*



\- Se requieren límites de concurrencia.

\- La cancelación debe ser cooperativa.

\- El paralelismo no debe saturar el almacenamiento.



\## \*\*ADR-012 — Abstracción multiplataforma\*\*



\*\*Contexto:\*\* las APIs de archivos y los permisos cambian entre Windows y Linux.



\*\*Decisión:\*\* interfaces comunes con adaptadores específicos.



\*\*Consecuencias:\*\*



\- Las abstracciones comunes no deben ocultar diferencias importantes.

\- Las capacidades no soportadas deben reportarse explícitamente.

\- Se necesitan tests nativos en ambas plataformas.



\## \*\*ADR-013 — Incremental Scanning\*\*



\*\*Contexto:\*\* volver a analizar millones de archivos desde cero puede ser costoso.



\*\*Decisión propuesta:\*\* almacenar snapshots y aprovechar mecanismos nativos de detección de cambios cuando estén disponibles.



\*\*Consecuencias:\*\* los resultados incrementales deberán indicar si están completos, si han perdido eventos o si requieren una reconciliación mediante escaneo completo.



\## \*\*ADR-014 — NTFS Optimized Backend\*\*



\*\*Contexto:\*\* el recorrido tradicional puede ser lento en discos con muchos archivos.



\*\*Decisión propuesta:\*\* añadir una implementación optimizada para NTFS después de validar el scanner común.



\*\*Consecuencias:\*\* código específico de Windows, mayores exigencias de permisos y pruebas adicionales de integridad.



\## \*\*ADR-015 — Plugins externos\*\*



\*\*Contexto:\*\* los limpiadores especializados podrían ampliar el producto.



\*\*Decisión:\*\* aplazar la ejecución de plugins externos.



Inicialmente, los providers serán código nativo incluido en Aegis. Un futuro sistema de extensiones deberá utilizar manifiestos declarativos y capacidades limitadas, nunca conceder a un plugin acceso irrestricto al sistema de archivos.



\# \*\*9. Tecnologías y dependencias\*\*



Las dependencias son candidatas para la implementación; las versiones concretas deberán fijarse y verificarse al crear el workspace, evitando actualizaciones incompatibles.



\## \*\*9.1. Rust\*\*



| Dependencia          | Uso                                        |

| -------------------- | ------------------------------------------ |

| `tokio`              | Runtime asíncrono                          |

| `rayon`              | Paralelismo CPU                            |

| `jwalk`              | Recorrido paralelo de directorios          |

| `walkdir`            | Recorrido alternativo                      |

| `windows`            | APIs de Windows                            |

| `nix`                | Integración con APIs Unix                  |

| `libc`               | APIs de bajo nivel                         |

| `serde`              | Serialización                              |

| `serde\_json`         | JSON                                       |

| `uuid`               | Identificadores                            |

| `thiserror`          | Errores                                    |

| `anyhow`             | Contexto de errores en aplicación          |

| `tracing`            | Observabilidad                             |

| `tracing-subscriber` | Configuración de logs                      |

| `rusqlite`           | SQLite                                     |

| `sqlx`               | Alternativa asíncrona para SQLite          |

| `blake3`             | Hashing                                    |

| `sha2`               | Hashing criptográfico cuando sea necesario |

| `chrono`             | Fechas                                     |

| `futures`            | Abstracciones asíncronas                   |

| `parking\_lot`        | Sincronización                             |

| `bytes`              | Gestión de buffers                         |



No instalaría simultáneamente `rusqlite` y `sqlx` sin una necesidad concreta. Elegiría `rusqlite` inicialmente por simplicidad, y ejecutaría sus operaciones en un pool de bloqueo controlado para no bloquear Tokio.



\### \*\*Dependencias específicas\*\*



Windows:



\- APIs de Win32.

\- APIs de seguridad y ACL.

\- Identificación de archivos.

\- Información de volúmenes.

\- Reparse points.

\- Registro de Windows.

\- NTFS USN Journal en una fase posterior.



Linux:



\- `stat` y `statx`.

\- `openat` y operaciones relativas a directorios.

\- Información de montajes.

\- Permisos y propietarios.

\- Integración con XDG.

\- Detección de paquetes Flatpak y Snap.



\## \*\*9.2. Frontend\*\*



| Tecnología     | Uso                                     |

| -------------- | --------------------------------------- |

| React          | UI                                      |

| TypeScript     | Tipado                                  |

| Vite           | Build                                   |

| Tailwind CSS   | Estilos                                 |

| shadcn/ui      | Componentes                             |

| Zustand        | Estado                                  |

| TanStack Query | Consultas y caché                       |

| TanStack Table | Tablas                                  |

| Apache ECharts | Visualizaciones                         |

| React Flow     | Opcional, visualizaciones de relaciones |

| Zod            | Validación de contratos                 |



Para el Treemap, ECharts es una opción inicial muy interesante porque permite representar grandes cantidades de elementos sin implementar un motor gráfico propio.



\## \*\*9.3. Herramientas de desarrollo\*\*



\- Cargo workspace.

\- Clippy.

\- Rustfmt.

\- Nextest.

\- Vitest.

\- Playwright.

\- Cargo audit.

\- Cargo deny.

\- GitHub Actions.



La integración continua deberá compilar y ejecutar tests tanto en Windows como en Linux.



\# \*\*10. Contratos de comunicación Tauri\*\*



El frontend no tendrá acceso a los crates directamente.



Toda interacción pasará por comandos Tauri y eventos.



\## \*\*10.1. Comandos\*\*



Propongo organizar los comandos por dominio.



| Dominio         | Comando                   | Función                     |

| --------------- | ------------------------- | --------------------------- |

| Scanner         | `scan\_start`              | Iniciar análisis            |

| Scanner         | `scan\_cancel`             | Cancelar análisis           |

| Scanner         | `scan\_get\_status`         | Consultar estado            |

| Scanner         | `scan\_get\_results`        | Consultar resultados        |

| Analyzer        | `analyzer\_get\_tree`       | Obtener árbol               |

| Analyzer        | `analyzer\_get\_treemap`    | Obtener datos del Treemap   |

| Analyzer        | `analyzer\_get\_extensions` | Estadísticas de extensiones |

| Recommendations | `recommendations\_list`    | Obtener recomendaciones     |

| Recommendations | `recommendation\_explain`  | Explicar una recomendación  |

| Cleanup         | `cleanup\_create\_plan`     | Crear plan                  |

| Cleanup         | `cleanup\_preview`         | Simular operación           |

| Cleanup         | `cleanup\_confirm`         | Confirmar ejecución         |

| Cleanup         | `cleanup\_cancel`          | Cancelar operación          |

| Quarantine      | `quarantine\_list`         | Listar elementos            |

| Quarantine      | `quarantine\_restore`      | Restaurar elemento          |

| Applications    | `applications\_list`       | Aplicaciones identificadas  |

| Applications    | `applications\_analyze`    | Analizar datos residuales   |

| Settings        | `settings\_get`            | Obtener configuración       |

| Settings        | `settings\_update`         | Modificar configuración     |



La confirmación de limpieza debe ser una acción explícita, no una consecuencia de abrir una pantalla o seleccionar una recomendación.



\## \*\*10.2. Ejemplo de comunicación\*\*



Inicio de un análisis:



```

// Defines the scanning request contract.

interface ScanRequest {

&#x20; roots: string\[];

&#x20; mode: "quick" | "full" | "deep" | "targeted";

&#x20; includeHidden: boolean;

}



// Starts a scan through the Tauri backend.

const scanId = await invoke<string>(

&#x20; "scan\_start",

&#x20; { request }

);

```



Recepción del progreso:



```

// Defines the scanning progress event.

interface ScanProgress {

&#x20; scanId: string;

&#x20; processedEntries: number;

&#x20; discoveredDirectories: number;

&#x20; discoveredFiles: number;

&#x20; totalBytes: number;

&#x20; errors: number;

}



// Subscribes to scan progress updates.

const unlisten = await listen<ScanProgress>(

&#x20; "scan:progress",

&#x20; (event) => {

&#x20;   updateScanProgress(event.payload);

&#x20; }

);

```



La interfaz deberá liberar los listeners cuando los componentes se desmonten.



\## \*\*10.3. Seguridad de Tauri\*\*



Aplicaría estas restricciones:



\- Comandos tipados.

\- Validación de todos los argumentos.

\- Sin permisos de filesystem generales en el frontend.

\- Sin acceso arbitrario a shell.

\- Sin comandos genéricos de ejecución de procesos.

\- Sin exposición de operaciones de eliminación directas.

\- Capacidades Tauri mínimas.

\- CSP restrictiva.

\- Dependencias frontend auditadas.



El frontend podrá solicitar una operación sobre un identificador de candidato, pero nunca enviar una ruta y ordenar que se elimine.



\# \*\*11. Diseño funcional de la interfaz\*\*



La interfaz debería facilitar tanto el diagnóstico como la limpieza.



\## \*\*11.1. Navegación\*\*



\*\*AEGIS\*\*



Protected



Overview



Storage Analyzer



Smart Cleanup



Applications



Duplicate Finder



Storage Explorer



Storage Insights



Quarantine



Cleanup History



Settings



\## \*\*11.2. Dashboard\*\*



La pantalla principal contendrá:



\- Espacio total.

\- Espacio ocupado.

\- Espacio disponible.

\- Espacio potencialmente recuperable.

\- Último análisis.

\- Recomendaciones prioritarias.

\- Distribución por categorías.

\- Evolución del almacenamiento.



El espacio recuperable se dividirá en:



\- Verificado y limpiable.

\- Condicional.

\- Pendiente de revisión.



Nunca se sumarán los elementos de revisión al espacio que Aegis garantiza poder recuperar.



\## \*\*11.3. Storage Analyzer\*\*



\[WinDirStat Review: Visual Treemap to Find What’s Eating Disk Space in Windows | Windows Forum](https://images.openai.com/static-rsc-4/AEPrRXWolPvrC1fcaiZ4LuwNaEjGc9WMNXAAM2O7Am8CbTUq82c\_VY9smIsbG6bnDcz\_zYAOc3N-9R7RiWo-lIXxqNzwlX7UFz3wFsZY8WIJSsEQxymPiIjg6QsWTFK3Cg-\_BrL2cTwHwcQ2KRdJCp\_bUvCUwqzWgoZmuyZZs-E?purpose=inline)



\[windowsforum.com](https://windowsforum.com/threads/windirstat-review-visual-treemap-to-find-whats-eating-disk-space-in-windows.419672/?utm\_source=chatgpt.com)



La pantalla tendrá:



\- Selector de unidad/directorio.

\- Configuración del análisis.

\- Árbol jerárquico.

\- Treemap interactivo.

\- Tabla de archivos.

\- Filtros.

\- Panel de detalles.



Seleccionar una carpeta del Treemap permitirá profundizar en ella sin iniciar otro análisis completo.



\## \*\*11.4. Smart Cleanup\*\*



\[사용법 가이드 - Lutimize](https://images.openai.com/static-rsc-4/75RvDYvtzDdzb-fLA11NHjYBufYYXgD-4vVhVnt2UitmdK2hJW\_Wpp3i\_qFNnXGa2pWKH8FsDlKYUB\_g-R8rJPKGVXxtpDMOaEO7NNFKV7RdP2sDvhxhsokn2dKXQCdWo2USZvBDrMQz73zQpnsm1oJEcpFpiOh3kiI3e5\_0dcU?purpose=inline)



\[lutimize.com](https://lutimize.com/guide/?lang=ko\\\&utm\_source=chatgpt.com)



Cada recomendación tendrá:



\- Nombre.

\- Categoría.

\- Tamaño.

\- Ubicación.

\- Aplicación asociada.

\- Confianza de la clasificación.

\- Riesgo.

\- Explicación.

\- Estrategia disponible.

\- Espacio recuperable estimado.



El usuario podrá seleccionar varias recomendaciones, pero la aplicación volverá a validar cada una independientemente.



\## \*\*11.5. Application Manager\*\*



\[Boost Your macOS Performance with These 15 Free Cleaning Apps](https://images.openai.com/static-rsc-4/B4phbeqtwxYXKQlvHDlW0fUvjXLi1iCrOlR3gVEvYzj1rRpSjFNzjhHhRe4EhCX5LNEHFSCZvn6oI1-nMwwdUuQ4WDVITVIT\_epl0inUDfk6\_NVJBoVjjcdz3c0Xe\_d2yg-KkRzekdwVzn6KmZAqYC1LsS\_f5KAwcFAl3rvIi9E?purpose=inline)



\[medevel.com](https://medevel.com/clean-macos-1400/?utm\_source=chatgpt.com)



Mostrará las aplicaciones detectadas y:



\- Tamaño de instalación conocido.

\- Datos adicionales.

\- Caché.

\- Configuración.

\- Archivos temporales.

\- Residuos potenciales.



Debe distinguirse entre tamaño instalado y espacio que realmente puede recuperar Aegis.



\## \*\*11.6. Settings\*\*



Secciones:



\- General.

\- Scan Configuration.

\- Cleanup Policies.

\- Security.

\- Quarantine.

\- History \& Retention.

\- Performance.

\- Appearance.

\- Advanced.



No permitiría desactivar las protecciones críticas.



\# \*\*12. Plan detallado de implementación\*\*



Este es el orden que recomiendo seguir. La idea es que cada etapa produzca un resultado funcional y comprobable.



No empezaría por el diseño visual ni por el sistema de recomendaciones. Primero hay que establecer una base segura.



\## \*\*Roadmap de implementación\*\*



\# \*\*8 etapas\*\*



Desde el núcleo técnico hasta una versión distribuible y completa.



1\. \*\*Etapa 0 — Project Foundation\*\*



&#x20;  Prioridad máxima



&#x20;  Workspace, contratos, Tauri, SQLite, CI y arquitectura de seguridad.

2\. \*\*Etapa 1 — Filesystem Engine\*\*



&#x20;  Recorrido, metadatos, tamaños, permisos, abstracción multiplataforma y scanner.

3\. \*\*Etapa 2 — Storage Analyzer\*\*



&#x20;  Árbol, Treemap, filtros, clasificación y estadísticas.

4\. \*\*Etapa 3 — Intelligence Engine\*\*



&#x20;  Aplicaciones, reglas, candidatos y recomendaciones explicables.

5\. \*\*Etapa 4 — Safe Cleanup\*\*



&#x20;  Planes, validación, eliminación directa, cuarentena y restauración.

6\. \*\*Etapa 5 — Advanced Providers\*\*



&#x20;  Cachés, aplicaciones, desarrollo, datos residuales y duplicados.

7\. \*\*Etapa 6 — Storage Insights\*\*



&#x20;  Snapshots, análisis incremental, crecimiento e informes.

8\. \*\*Etapa 7 — Release\*\*



&#x20;  Instaladores, portable, pruebas de seguridad, optimización y documentación.



\## \*\*Etapa 0 — Project Foundation\*\*



\*\*Objetivo:\*\* crear la infraestructura técnica y definir los límites de seguridad antes de implementar cualquier limpieza.



\### \*\*0.1. Inicialización\*\*



Crear:



\- Workspace Cargo.

\- Proyecto Tauri.

\- Frontend React.

\- Configuración TypeScript.

\- Estructura de crates.

\- Configuración de linting.

\- CI para Windows y Linux.



\### \*\*0.2. Implementación de\&#x20;\*\*`aegis-core`



Crear:



\- Identificadores.

\- Entidades.

\- Enumeraciones.

\- Tipos de errores.

\- Contratos compartidos.

\- Versionado de modelos.



\### \*\*0.3. Implementación de\&#x20;\*\*`aegis-platform`



Crear las interfaces de:



\- Información de volúmenes.

\- Identificación de archivos.

\- Detección de sistemas de archivos.

\- Propiedades del sistema operativo.

\- Permisos.

\- Montajes.

\- Rutas de datos de usuario.



\### \*\*0.4. Implementación de\&#x20;\*\*`aegis-security`



Prioridad absoluta:



\- Registro de rutas protegidas.

\- Políticas de denegación.

\- Evaluación de alcance.

\- Contratos de autorización.

\- Validación de identidad.

\- Política fail-closed.



\### \*\*0.5. Persistencia\*\*



Crear SQLite y las primeras migraciones:



\- `scan\_jobs`.

\- `cleanup\_rules`.

\- `audit\_records`.

\- `settings`.



\### \*\*0.6. Frontend\*\*



Implementar:



\- Layout.

\- Navegación.

\- Dashboard vacío.

\- Gestión de estado.

\- Integración IPC.

\- Sistema de eventos.

\- Diseño base.



\### \*\*Criterios de aceptación\*\*



\- El proyecto compila en Windows.

\- El proyecto compila en Linux.

\- Los crates están separados.

\- Tauri se comunica con Rust.

\- SQLite funciona.

\- El motor de políticas deniega objetivos desconocidos.

\- El motor de seguridad puede ejecutarse sin interfaz.

\- Los tests verifican las prioridades de denegación.

\- No existe ninguna función genérica de eliminación.



\*\*Entregable:\*\* Aegis Foundation 0.1.



\## \*\*Etapa 1 — Filesystem Engine\*\*



\*\*Objetivo:\*\* construir un scanner confiable y eficiente.



\### \*\*Implementación\*\*



1\. Selección de directorios.

2\. Validación de raíces.

3\. Recorrido recursivo.

4\. Gestión de permisos.

5\. Recolección de metadatos.

6\. Identificación de directorios.

7\. Cálculo de tamaños.

8\. Control de symlinks.

9\. Gestión de errores.

10\. Cancelación.



\### \*\*Arquitectura de concurrencia\*\*



Propongo una arquitectura productor-consumidor:



\\#chatgpt-mermaid-\\\_r\_mg\\\_{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;fill:rgb(237, 237, 237);}@keyframes edge-animation-frame{from{stroke-dashoffset:0;}}@keyframes dash{to{stroke-dashoffset:0;}}#chatgpt-mermaid-\\\_r\_mg\\\_ .edge-animation-slow{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 50s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\\\_r\_mg\\\_ .edge-animation-fast{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 20s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\\\_r\_mg\\\_ .error-icon{fill:rgb(48, 48, 48);}#chatgpt-mermaid-\\\_r\_mg\\\_ .error-text{fill:rgb(237, 237, 237);stroke:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_mg\\\_ .edge-thickness-normal{stroke-width:1px;}#chatgpt-mermaid-\\\_r\_mg\\\_ .edge-thickness-thick{stroke-width:3.5px;}#chatgpt-mermaid-\\\_r\_mg\\\_ .edge-pattern-solid{stroke-dasharray:0;}#chatgpt-mermaid-\\\_r\_mg\\\_ .edge-thickness-invisible{stroke-width:0;fill:none;}#chatgpt-mermaid-\\\_r\_mg\\\_ .edge-pattern-dashed{stroke-dasharray:3;}#chatgpt-mermaid-\\\_r\_mg\\\_ .edge-pattern-dotted{stroke-dasharray:2;}#chatgpt-mermaid-\\\_r\_mg\\\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_mg\\\_ .marker.cross{stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_mg\\\_ svg{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;}#chatgpt-mermaid-\\\_r\_mg\\\_ p{margin:0;}#chatgpt-mermaid-\\\_r\_mg\\\_ .label{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";color:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_mg\\\_ .cluster-label text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_mg\\\_ .cluster-label span{color:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_mg\\\_ .cluster-label span p{background-color:transparent;}#chatgpt-mermaid-\\\_r\_mg\\\_ .label text,#chatgpt-mermaid-\\\_r\_mg\\\_ span{fill:rgb(237, 237, 237);color:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_mg\\\_ .node rect,#chatgpt-mermaid-\\\_r\_mg\\\_ .node circle,#chatgpt-mermaid-\\\_r\_mg\\\_ .node ellipse,#chatgpt-mermaid-\\\_r\_mg\\\_ .node polygon,#chatgpt-mermaid-\\\_r\_mg\\\_ .node path{fill:rgb(9, 23, 44);stroke:rgb(31, 78, 148);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_mg\\\_ .rough-node .label text,#chatgpt-mermaid-\\\_r\_mg\\\_ .node .label text,#chatgpt-mermaid-\\\_r\_mg\\\_ .image-shape .label,#chatgpt-mermaid-\\\_r\_mg\\\_ .icon-shape .label{text-anchor:middle;}#chatgpt-mermaid-\\\_r\_mg\\\_ .node .katex path{fill:#000;stroke:#000;stroke-width:1px;}#chatgpt-mermaid-\\\_r\_mg\\\_ .rough-node .label,#chatgpt-mermaid-\\\_r\_mg\\\_ .node .label,#chatgpt-mermaid-\\\_r\_mg\\\_ .image-shape .label,#chatgpt-mermaid-\\\_r\_mg\\\_ .icon-shape .label{text-align:center;}#chatgpt-mermaid-\\\_r\_mg\\\_ .node.clickable{cursor:pointer;}#chatgpt-mermaid-\\\_r\_mg\\\_ .root .anchor path{fill:rgb(175, 175, 175)!important;stroke-width:0;stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_mg\\\_ .arrowheadPath{fill:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_mg\\\_ .edgePath .path{stroke:rgb(175, 175, 175);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_mg\\\_ .flowchart-link{stroke:rgb(175, 175, 175);fill:none;}#chatgpt-mermaid-\\\_r\_mg\\\_ .edgeLabel{background-color:rgb(0, 0, 0);text-align:center;}#chatgpt-mermaid-\\\_r\_mg\\\_ .edgeLabel p{background-color:rgb(0, 0, 0);}#chatgpt-mermaid-\\\_r\_mg\\\_ .edgeLabel rect{opacity:0.5;background-color:rgb(0, 0, 0);fill:rgb(0, 0, 0);}#chatgpt-mermaid-\\\_r\_mg\\\_ .labelBkg{background-color:rgba(0, 0, 0, 0.5);}#chatgpt-mermaid-\\\_r\_mg\\\_ .cluster rect{fill:rgb(48, 48, 48);stroke:rgba(255, 255, 255, 0.15);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_mg\\\_ .cluster text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_mg\\\_ .cluster span{color:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_mg\\\_ div.mermaidTooltip{position:absolute;text-align:center;max-width:200px;padding:2px;font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:12px;background:rgb(48, 48, 48);border:1px solid rgba(255, 255, 255, 0.15);border-radius:2px;pointer-events:none;z-index:100;}#chatgpt-mermaid-\\\_r\_mg\\\_ .flowchartTitleText{text-anchor:middle;font-size:18px;fill:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_mg\\\_ rect.text{fill:none;stroke-width:0;}#chatgpt-mermaid-\\\_r\_mg\\\_ .icon-shape,#chatgpt-mermaid-\\\_r\_mg\\\_ .image-shape{background-color:rgb(0, 0, 0);text-align:center;}#chatgpt-mermaid-\\\_r\_mg\\\_ .icon-shape p,#chatgpt-mermaid-\\\_r\_mg\\\_ .image-shape p{background-color:rgb(0, 0, 0);padding:2px;}#chatgpt-mermaid-\\\_r\_mg\\\_ .icon-shape .label rect,#chatgpt-mermaid-\\\_r\_mg\\\_ .image-shape .label rect{opacity:0.5;background-color:rgb(0, 0, 0);fill:rgb(0, 0, 0);}#chatgpt-mermaid-\\\_r\_mg\\\_ .label-icon{display:inline-block;height:1em;overflow:visible;vertical-align:-0.125em;}#chatgpt-mermaid-\\\_r\_mg\\\_ .node .label-icon path{fill:currentColor;stroke:revert;stroke-width:revert;}#chatgpt-mermaid-\\\_r\_mg\\\_ .node .neo-node{stroke:rgb(31, 78, 148);}#chatgpt-mermaid-\\\_r\_mg\\\_ \[data-look="neo"].node rect,#chatgpt-mermaid-\\\_r\_mg\\\_ \[data-look="neo"].cluster rect,#chatgpt-mermaid-\\\_r\_mg\\\_ \[data-look="neo"].node polygon{stroke:url(#chatgpt-mermaid-\\\_r\_mg\\\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_mg\\\_ \[data-look="neo"].swimlane.cluster rect{filter:none;}#chatgpt-mermaid-\\\_r\_mg\\\_ \[data-look="neo"].node path{stroke:url(#chatgpt-mermaid-\\\_r\_mg\\\_-gradient);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_mg\\\_ \[data-look="neo"].node .outer-path{filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_mg\\\_ \[data-look="neo"].node .neo-line path{stroke:rgb(31, 78, 148);filter:none;}#chatgpt-mermaid-\\\_r\_mg\\\_ \[data-look="neo"].node circle{stroke:url(#chatgpt-mermaid-\\\_r\_mg\\\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_mg\\\_ \[data-look="neo"].node circle .state-start{fill:#000000;}#chatgpt-mermaid-\\\_r\_mg\\\_ \[data-look="neo"].icon-shape .icon{fill:url(#chatgpt-mermaid-\\\_r\_mg\\\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_mg\\\_ \[data-look="neo"].icon-shape .icon-neo path{stroke:url(#chatgpt-mermaid-\\\_r\_mg\\\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_mg\\\_ .node text{font-size:14px;font-weight:600;letter-spacing:normal;fill:rgb(153, 206, 255);}#chatgpt-mermaid-\\\_r\_mg\\\_ .edgeLabels text{font-size:13px;font-weight:600;letter-spacing:-0.08px;fill:rgb(153, 206, 255);}#chatgpt-mermaid-\\\_r\_mg\\\_ .node tspan\[font-weight="normal"],#chatgpt-mermaid-\\\_r\_mg\\\_ .edgeLabels tspan\[font-weight="normal"]{font-weight:600;}#chatgpt-mermaid-\\\_r\_mg\\\_ .edgeLabel .label rect{opacity:1;rx:13px;ry:13px;fill:rgb(0, 14, 26);stroke:rgb(26, 62, 95);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_mg\\\_ .node rect,#chatgpt-mermaid-\\\_r\_mg\\\_ .node circle,#chatgpt-mermaid-\\\_r\_mg\\\_ .node ellipse,#chatgpt-mermaid-\\\_r\_mg\\\_ .node polygon,#chatgpt-mermaid-\\\_r\_mg\\\_ .node path{fill:rgb(0, 40, 77);stroke:rgba(255, 255, 255, 0.1);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_mg\\\_ .node rect{rx:16px;ry:16px;}#chatgpt-mermaid-\\\_r\_mg\\\_ .mermaid-decision .label-container{fill:rgb(0, 14, 26);stroke:rgb(26, 62, 95);stroke-dasharray:2,2;}#chatgpt-mermaid-\\\_r\_mg\\\_ .edgePaths .flowchart-link{stroke:rgb(175, 175, 175);stroke-width:1px;stroke-linecap:round;stroke-linejoin:round;}#chatgpt-mermaid-\\\_r\_mg\\\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_mg\\\_ :root{--mermaid-font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";}Root ScannerDirectory QueueTraversal WorkersMetadata WorkersBatch AggregatorSQLite WriterProgress Events



No crearía un thread por archivo ni almacenaría millones de resultados simultáneamente en memoria.



Se utilizarán lotes, límites de concurrencia y backpressure.



\### \*\*Métricas\*\*



\- Archivos procesados.

\- Directorios procesados.

\- Bytes lógicos.

\- Bytes asignados conocidos.

\- Errores.

\- Archivos omitidos.

\- Tiempo de ejecución.

\- Velocidad de procesamiento.



\### \*\*Criterios de aceptación\*\*



\- Puede analizar directorios recursivamente.

\- Puede analizar unidades completas dentro de los permisos disponibles.

\- No sigue symlinks por defecto.

\- No escapa del alcance seleccionado.

\- No bloquea la interfaz.

\- Puede cancelarse.

\- No falla completamente ante archivos inaccesibles.

\- Distingue tamaño lógico y asignado.

\- Los resultados son consistentes en Windows y Linux.



\*\*Entregable:\*\* Aegis Scanner 0.2.



\## \*\*Etapa 2 — Storage Analyzer\*\*



\*\*Objetivo:\*\* convertir los resultados del scanner en una herramienta de análisis visual.



\### \*\*Implementación\*\*



\- Construcción del árbol jerárquico.

\- Agregación de tamaños.

\- Estadísticas por extensión.

\- Estadísticas por categoría.

\- Ordenamiento.

\- Búsqueda.

\- Filtros.

\- Treemap.

\- File Explorer.

\- Panel de detalles.



\### \*\*Optimización\*\*



El frontend no debe recibir todo el contenido de un análisis masivo.



Se utilizará paginación y consultas por niveles.



Para el Treemap, el backend enviará una representación agregada y limitada según el nivel de profundidad seleccionado.



\### \*\*Criterios de aceptación\*\*



\- Treemap interactivo.

\- Navegación jerárquica.

\- Ordenamiento por tamaño.

\- Filtros por extensión.

\- Estadísticas correctas.

\- Navegación sin volver a escanear.

\- Buen comportamiento con grandes cantidades de entradas.



\*\*Entregable:\*\* Aegis Analyzer 0.3.



\## \*\*Etapa 3 — Intelligence Engine\*\*



\*\*Objetivo:\*\* implementar el motor que diferencia a Aegis de otros analizadores.



\### \*\*Implementación\*\*



1\. Catálogo de reglas.

2\. Versionado.

3\. Validación de reglas.

4\. Clasificación de aplicaciones.

5\. Detección de cachés.

6\. Identificación de temporales.

7\. Identificación de datos residuales.

8\. Detección de oportunidades.

9\. Puntuación de confianza.

10\. Explicaciones.



\### \*\*Primer catálogo\*\*



| Provider       | Primera funcionalidad                    |

| -------------- | ---------------------------------------- |

| Windows System | Identificación de componentes protegidos |

| Linux System   | Identificación de componentes protegidos |

| Browser        | Cachés                                   |

| Development    | npm, pnpm, pip, Cargo                    |

| Application    | Temporales                               |

| Orphan Data    | Identificación de residuos               |



\### \*\*Criterios de aceptación\*\*



\- Cada recomendación tiene una regla de origen.

\- Las recomendaciones son reproducibles.

\- Los candidatos desconocidos no son limpiables.

\- Las reglas se pueden probar independientemente.

\- La explicación muestra las evidencias.

\- Las recomendaciones se actualizan al cambiar el estado de una aplicación.

\- El espacio recuperable no se calcula duplicando archivos compartidos.



\*\*Entregable:\*\* Aegis Intelligence 0.4.



\## \*\*Etapa 4 — Safe Cleanup\*\*



\*\*Objetivo:\*\* habilitar operaciones reales.



Esta será la etapa más delicada.



\### \*\*Implementación\*\*



\- Creación de planes.

\- Simulación.

\- Confirmación explícita.

\- Validación de identidad.

\- Ejecución directa.

\- Cuarentena.

\- Restauración.

\- Registro de operaciones.

\- Recuperación ante interrupciones.



\### \*\*Orden de desarrollo\*\*



Primero implementaría la cuarentena para un conjunto muy reducido de candidatos de prueba.



Después añadiría la eliminación directa de cachés de bajo riesgo.



No comenzaría con datos residuales ni directorios completos de aplicaciones.



\### \*\*Criterios de aceptación\*\*



\- El scanner no puede eliminar.

\- El cleaner requiere autorización.

\- Los archivos protegidos son rechazados.

\- Las rutas manipuladas son rechazadas.

\- Los cambios de identidad son detectados.

\- Los planes se vuelven a validar antes de ejecutar.

\- La cuarentena permite restauración.

\- Las operaciones parciales quedan registradas.

\- No hay limpieza silenciosa.

\- La interfaz muestra los resultados reales de la operación.



\*\*Entregable:\*\* Aegis Cleanup 0.5.



\## \*\*Etapa 5 — Advanced Providers\*\*



\*\*Objetivo:\*\* ampliar la cantidad de espacio que Aegis puede recuperar de manera segura.



Orden recomendado:



1\. Cachés de navegadores.

2\. Cachés de herramientas de desarrollo.

3\. Temporales de aplicaciones.

4\. Cachés de gestores de paquetes.

5\. Cachés de aplicaciones de escritorio.

6\. Detección de residuos de aplicaciones desinstaladas.

7\. Duplicados.

8\. Gestión de papelera.



Cada proveedor tendrá tests específicos por plataforma.



En particular, los limpiadores de Docker, Steam y gestores de paquetes deberán utilizar mecanismos propios de sus aplicaciones siempre que estén disponibles, en lugar de borrar indiscriminadamente sus directorios internos.



\*\*Entregable:\*\* Aegis Providers 0.6.



\## \*\*Etapa 6 — Storage Insights\*\*



\*\*Objetivo:\*\* convertir los análisis en información histórica.



Implementación:



\- Snapshots.

\- Comparación de análisis.

\- Evolución de directorios.

\- Tendencias.

\- Alertas.

\- Detección de crecimiento.

\- Limpieza programada.



La limpieza programada solo podrá ejecutar reglas expresamente habilitadas y de bajo riesgo. Nunca podrá ampliar el alcance o autorizar categorías nuevas por sí misma.



\*\*Entregable:\*\* Aegis Insights 0.7.



\## \*\*Etapa 7 — Release\*\*



\*\*Objetivo:\*\* preparar una versión distribuible.



\### \*\*Windows\*\*



\- Instalador MSI o NSIS.

\- Portable.

\- Firma de binarios cuando sea posible.

\- Configuración de datos local.

\- Pruebas en diferentes versiones de Windows.



\### \*\*Linux\*\*



\- AppImage.

\- Paquete DEB.

\- Paquete RPM.

\- Portable cuando las dependencias lo permitan.



\### \*\*Criterios de aceptación\*\*



\- Instalación limpia.

\- Desinstalación sin pérdida de datos de usuario.

\- Portable funcional.

\- Base de datos migrable.

\- Logs accesibles.

\- Reglas versionadas.

\- Tests de seguridad satisfactorios.

\- Builds reproducibles en CI.

\- Documentación de usuario.

\- Documentación de desarrollo.



\*\*Entregable:\*\* Aegis 1.0.



\# \*\*13. Estrategia de pruebas\*\*



No podemos tratar las pruebas de seguridad como un conjunto más de tests unitarios.



Tendremos una estrategia de cuatro niveles.



\## \*\*13.1. Unit Tests\*\*



Para:



\- Clasificación.

\- Motor de reglas.

\- Evaluación de políticas.

\- Agregación de tamaños.

\- Cálculo de recomendaciones.

\- Máquina de estados.

\- Serialización.



\## \*\*13.2. Integration Tests\*\*



Para:



\- Scanner + filesystem.

\- Scanner + SQLite.

\- Rules + Security.

\- Security + Cleaner.

\- Provider + Cleaner.

\- Cleaner + Quarantine.



\## \*\*13.3. Security Tests\*\*



Crearía un conjunto de fixtures especialmente diseñado:



```

fixtures/

├── safe-cache/

│   ├── browser/

│   ├── application/

│   └── development/

│

├── protected/

│   ├── simulated-system/

│   ├── critical-config/

│   └── application-data/

│

├── malicious/

│   ├── symlink-escape/

│   ├── junction-escape/

│   ├── hardlink-target/

│   ├── path-traversal/

│   └── identity-change/

│

└── unknown/

&#x20;   ├── random-files/

&#x20;   └── ambiguous-directories/

```



Los tests de eliminación deben ejecutarse exclusivamente sobre directorios temporales aislados, nunca sobre directorios reales del sistema.



\## \*\*13.4. Property-Based Testing\*\*



Utilizaría `proptest` para generar estructuras de directorios y verificar invariantes:



\- Ninguna ruta fuera del alcance puede limpiarse.

\- Ningún objetivo sin regla puede limpiarse.

\- Una denegación de seguridad no puede convertirse en autorización por otra regla.

\- Los enlaces no pueden provocar escapes.

\- Los cambios de identidad invalidan la operación.

\- Una operación cancelada no debe reportarse como completada.



También implementaría fuzzing para los parsers de reglas, serializadores y componentes de rutas.



\## \*\*13.5. Performance Tests\*\*



Mediría:



| Métrica             | Objetivo de ingeniería           |

| ------------------- | -------------------------------- |

| Memoria del scanner | Acotada y configurable           |

| Uso de CPU          | Controlado                       |

| Interfaz            | Sin bloqueos durante el análisis |

| Cancelación         | Cooperativa y predecible         |

| SQLite              | Escrituras agrupadas             |

| Treemap             | Renderizado progresivo           |

| Escaneo incremental | Consistencia verificable         |



No establecería todavía una cifra absoluta de archivos por segundo. El rendimiento depende demasiado del disco, sistema de archivos, caché del sistema operativo y número de archivos.



Primero construiremos benchmarks reproducibles y después fijaremos objetivos de rendimiento por plataforma.



\# \*\*14. Distribución y arquitectura de compilación\*\*



Aegis tendrá dos modalidades de distribución, pero ambas compartirán exactamente el mismo núcleo.



\## \*\*14.1. Portable\*\*



Características:



\- No requiere instalación.

\- Configuración independiente.

\- Puede ejecutarse desde una unidad externa.

\- No requiere servicios permanentes.

\- Permite elegir dónde guardar los datos de Aegis.



En modo portable, la cuarentena deberá almacenarse en una ubicación persistente y verificable. No se debe asumir que la unidad externa estará siempre conectada.



\## \*\*14.2. Installer\*\*



Características:



\- Instalación tradicional.

\- Accesos directos.

\- Actualizaciones.

\- Configuración persistente.

\- Asociación de archivos de configuración, si se incorpora.

\- Desinstalación controlada.



\## \*\*14.3. Arquitectura de compilación\*\*



\\#chatgpt-mermaid-\\\_r\_pk\\\_{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;fill:rgb(237, 237, 237);}@keyframes edge-animation-frame{from{stroke-dashoffset:0;}}@keyframes dash{to{stroke-dashoffset:0;}}#chatgpt-mermaid-\\\_r\_pk\\\_ .edge-animation-slow{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 50s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\\\_r\_pk\\\_ .edge-animation-fast{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 20s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\\\_r\_pk\\\_ .error-icon{fill:rgb(48, 48, 48);}#chatgpt-mermaid-\\\_r\_pk\\\_ .error-text{fill:rgb(237, 237, 237);stroke:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_pk\\\_ .edge-thickness-normal{stroke-width:1px;}#chatgpt-mermaid-\\\_r\_pk\\\_ .edge-thickness-thick{stroke-width:3.5px;}#chatgpt-mermaid-\\\_r\_pk\\\_ .edge-pattern-solid{stroke-dasharray:0;}#chatgpt-mermaid-\\\_r\_pk\\\_ .edge-thickness-invisible{stroke-width:0;fill:none;}#chatgpt-mermaid-\\\_r\_pk\\\_ .edge-pattern-dashed{stroke-dasharray:3;}#chatgpt-mermaid-\\\_r\_pk\\\_ .edge-pattern-dotted{stroke-dasharray:2;}#chatgpt-mermaid-\\\_r\_pk\\\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_pk\\\_ .marker.cross{stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_pk\\\_ svg{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;}#chatgpt-mermaid-\\\_r\_pk\\\_ p{margin:0;}#chatgpt-mermaid-\\\_r\_pk\\\_ .label{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";color:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_pk\\\_ .cluster-label text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_pk\\\_ .cluster-label span{color:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_pk\\\_ .cluster-label span p{background-color:transparent;}#chatgpt-mermaid-\\\_r\_pk\\\_ .label text,#chatgpt-mermaid-\\\_r\_pk\\\_ span{fill:rgb(237, 237, 237);color:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_pk\\\_ .node rect,#chatgpt-mermaid-\\\_r\_pk\\\_ .node circle,#chatgpt-mermaid-\\\_r\_pk\\\_ .node ellipse,#chatgpt-mermaid-\\\_r\_pk\\\_ .node polygon,#chatgpt-mermaid-\\\_r\_pk\\\_ .node path{fill:rgb(9, 23, 44);stroke:rgb(31, 78, 148);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_pk\\\_ .rough-node .label text,#chatgpt-mermaid-\\\_r\_pk\\\_ .node .label text,#chatgpt-mermaid-\\\_r\_pk\\\_ .image-shape .label,#chatgpt-mermaid-\\\_r\_pk\\\_ .icon-shape .label{text-anchor:middle;}#chatgpt-mermaid-\\\_r\_pk\\\_ .node .katex path{fill:#000;stroke:#000;stroke-width:1px;}#chatgpt-mermaid-\\\_r\_pk\\\_ .rough-node .label,#chatgpt-mermaid-\\\_r\_pk\\\_ .node .label,#chatgpt-mermaid-\\\_r\_pk\\\_ .image-shape .label,#chatgpt-mermaid-\\\_r\_pk\\\_ .icon-shape .label{text-align:center;}#chatgpt-mermaid-\\\_r\_pk\\\_ .node.clickable{cursor:pointer;}#chatgpt-mermaid-\\\_r\_pk\\\_ .root .anchor path{fill:rgb(175, 175, 175)!important;stroke-width:0;stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_pk\\\_ .arrowheadPath{fill:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_pk\\\_ .edgePath .path{stroke:rgb(175, 175, 175);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_pk\\\_ .flowchart-link{stroke:rgb(175, 175, 175);fill:none;}#chatgpt-mermaid-\\\_r\_pk\\\_ .edgeLabel{background-color:rgb(0, 0, 0);text-align:center;}#chatgpt-mermaid-\\\_r\_pk\\\_ .edgeLabel p{background-color:rgb(0, 0, 0);}#chatgpt-mermaid-\\\_r\_pk\\\_ .edgeLabel rect{opacity:0.5;background-color:rgb(0, 0, 0);fill:rgb(0, 0, 0);}#chatgpt-mermaid-\\\_r\_pk\\\_ .labelBkg{background-color:rgba(0, 0, 0, 0.5);}#chatgpt-mermaid-\\\_r\_pk\\\_ .cluster rect{fill:rgb(48, 48, 48);stroke:rgba(255, 255, 255, 0.15);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_pk\\\_ .cluster text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_pk\\\_ .cluster span{color:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_pk\\\_ div.mermaidTooltip{position:absolute;text-align:center;max-width:200px;padding:2px;font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:12px;background:rgb(48, 48, 48);border:1px solid rgba(255, 255, 255, 0.15);border-radius:2px;pointer-events:none;z-index:100;}#chatgpt-mermaid-\\\_r\_pk\\\_ .flowchartTitleText{text-anchor:middle;font-size:18px;fill:rgb(237, 237, 237);}#chatgpt-mermaid-\\\_r\_pk\\\_ rect.text{fill:none;stroke-width:0;}#chatgpt-mermaid-\\\_r\_pk\\\_ .icon-shape,#chatgpt-mermaid-\\\_r\_pk\\\_ .image-shape{background-color:rgb(0, 0, 0);text-align:center;}#chatgpt-mermaid-\\\_r\_pk\\\_ .icon-shape p,#chatgpt-mermaid-\\\_r\_pk\\\_ .image-shape p{background-color:rgb(0, 0, 0);padding:2px;}#chatgpt-mermaid-\\\_r\_pk\\\_ .icon-shape .label rect,#chatgpt-mermaid-\\\_r\_pk\\\_ .image-shape .label rect{opacity:0.5;background-color:rgb(0, 0, 0);fill:rgb(0, 0, 0);}#chatgpt-mermaid-\\\_r\_pk\\\_ .label-icon{display:inline-block;height:1em;overflow:visible;vertical-align:-0.125em;}#chatgpt-mermaid-\\\_r\_pk\\\_ .node .label-icon path{fill:currentColor;stroke:revert;stroke-width:revert;}#chatgpt-mermaid-\\\_r\_pk\\\_ .node .neo-node{stroke:rgb(31, 78, 148);}#chatgpt-mermaid-\\\_r\_pk\\\_ \[data-look="neo"].node rect,#chatgpt-mermaid-\\\_r\_pk\\\_ \[data-look="neo"].cluster rect,#chatgpt-mermaid-\\\_r\_pk\\\_ \[data-look="neo"].node polygon{stroke:url(#chatgpt-mermaid-\\\_r\_pk\\\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_pk\\\_ \[data-look="neo"].swimlane.cluster rect{filter:none;}#chatgpt-mermaid-\\\_r\_pk\\\_ \[data-look="neo"].node path{stroke:url(#chatgpt-mermaid-\\\_r\_pk\\\_-gradient);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_pk\\\_ \[data-look="neo"].node .outer-path{filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_pk\\\_ \[data-look="neo"].node .neo-line path{stroke:rgb(31, 78, 148);filter:none;}#chatgpt-mermaid-\\\_r\_pk\\\_ \[data-look="neo"].node circle{stroke:url(#chatgpt-mermaid-\\\_r\_pk\\\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_pk\\\_ \[data-look="neo"].node circle .state-start{fill:#000000;}#chatgpt-mermaid-\\\_r\_pk\\\_ \[data-look="neo"].icon-shape .icon{fill:url(#chatgpt-mermaid-\\\_r\_pk\\\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_pk\\\_ \[data-look="neo"].icon-shape .icon-neo path{stroke:url(#chatgpt-mermaid-\\\_r\_pk\\\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\\\_r\_pk\\\_ .node text{font-size:14px;font-weight:600;letter-spacing:normal;fill:rgb(153, 206, 255);}#chatgpt-mermaid-\\\_r\_pk\\\_ .edgeLabels text{font-size:13px;font-weight:600;letter-spacing:-0.08px;fill:rgb(153, 206, 255);}#chatgpt-mermaid-\\\_r\_pk\\\_ .node tspan\[font-weight="normal"],#chatgpt-mermaid-\\\_r\_pk\\\_ .edgeLabels tspan\[font-weight="normal"]{font-weight:600;}#chatgpt-mermaid-\\\_r\_pk\\\_ .edgeLabel .label rect{opacity:1;rx:13px;ry:13px;fill:rgb(0, 14, 26);stroke:rgb(26, 62, 95);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_pk\\\_ .node rect,#chatgpt-mermaid-\\\_r\_pk\\\_ .node circle,#chatgpt-mermaid-\\\_r\_pk\\\_ .node ellipse,#chatgpt-mermaid-\\\_r\_pk\\\_ .node polygon,#chatgpt-mermaid-\\\_r\_pk\\\_ .node path{fill:rgb(0, 40, 77);stroke:rgba(255, 255, 255, 0.1);stroke-width:1px;}#chatgpt-mermaid-\\\_r\_pk\\\_ .node rect{rx:16px;ry:16px;}#chatgpt-mermaid-\\\_r\_pk\\\_ .mermaid-decision .label-container{fill:rgb(0, 14, 26);stroke:rgb(26, 62, 95);stroke-dasharray:2,2;}#chatgpt-mermaid-\\\_r\_pk\\\_ .edgePaths .flowchart-link{stroke:rgb(175, 175, 175);stroke-width:1px;stroke-linecap:round;stroke-linejoin:round;}#chatgpt-mermaid-\\\_r\_pk\\\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\\\_r\_pk\\\_ :root{--mermaid-font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";}Aegis WorkspaceCargo BuildFrontend BuildRust BinaryFrontend AssetsTauri BundleWindows InstallerWindows PortableLinux AppImageLinux DEB / RPM



Mantendría builds independientes para cada plataforma y arquitectura.



No utilizaría cross-compilation como única estrategia de distribución. Los instaladores finales deberán probarse en runners nativos de Windows y Linux.



\# \*\*15. Riesgos técnicos y decisiones preventivas\*\*



Hay algunos problemas que debemos tener presentes desde el principio.



| Riesgo                             | Impacto | Mitigación                                       |

| ---------------------------------- | ------- | ------------------------------------------------ |

| Escaneo de millones de archivos    | Alto    | Streaming, lotes y backpressure                  |

| SQLite demasiado grande            | Medio   | Retención y snapshots agregados                  |

| Falsos positivos de limpieza       | Crítico | Reglas estrictas y fail-closed                   |

| Diferencias entre Windows y Linux  | Alto    | Adaptadores nativos                              |

| Archivos bloqueados                | Medio   | Omitir y reportar                                |

| Enlaces y reparse points           | Crítico | Validación por identidad                         |

| Cachés de aplicaciones activas     | Alto    | Providers específicos y comprobación de procesos |

| Interrupciones durante la limpieza | Alto    | Máquina de estados y recuperación                |

| Cuarentena entre volúmenes         | Alto    | Verificación de copia y movimiento controlado    |

| Reglas desactualizadas             | Alto    | Versionado y compatibilidad                      |



\## \*\*Una decisión adicional: no utilizar IA para autorizar limpiezas\*\*



Mantendría esta decisión incluso si en el futuro añadimos funcionalidades inteligentes.



El motor de recomendaciones será determinista.



Podemos tener heurísticas para priorizar resultados, por ejemplo:



\- Cachés con crecimiento elevado.

\- Datos que llevan mucho tiempo sin modificarse.

\- Directorios de aplicaciones desinstaladas.

\- Archivos temporales reconocidos.



Pero una heurística no puede autorizar una eliminación.



La autorización siempre tendrá que proceder de una regla verificable.



\# \*\*16. Definición del MVP\*\*



Aunque el roadmap contempla ocho etapas, no esperaría hasta la versión 1.0 para tener una aplicación útil.



Mi propuesta es establecer tres grandes hitos.



\*\*MVP — Aegis 0.1\*\*



Primera versión funcional



\# \*\*Analizar y comprender\*\*



\- Scanner multiplataforma.

\- Selección de unidades y directorios.

\- Árbol de almacenamiento.

\- Treemap.

\- Estadísticas.

\- Primeras rutas protegidas.

\- Motor de reglas básico.

\- Dashboard.



\*\*Aegis 0.5 — Smart Cleanup\*\*



\# \*\*Recomendar y limpiar\*\*



\- Recomendaciones.

\- Clasificación de aplicaciones.

\- Detección de cachés.

\- Cuarentena.

\- Eliminación directa controlada.

\- Restauración.

\- Auditoría.



\*\*Aegis 1.0 — Complete\*\*



\# \*\*Optimizar y prevenir\*\*



\- Catálogo amplio de providers.

\- Datos huérfanos.

\- Duplicados.

\- Developer Cleanup.

\- Snapshots.

\- Storage Insights.

\- Portable e instaladores.



\# \*\*17. Criterios de calidad para considerar Aegis terminado\*\*



Definiría estos requisitos como condiciones de lanzamiento, no como funcionalidades opcionales.



| Área            | Requisito                                             |

| --------------- | ----------------------------------------------------- |

| Seguridad       | Ninguna eliminación sin autorización explícita        |

| Seguridad       | Protección independiente de las reglas de proveedores |

| Seguridad       | Revalidación inmediatamente antes de ejecutar         |

| Seguridad       | Sin operaciones genéricas de borrado                  |

| Scanner         | Análisis de directorios y unidades seleccionadas      |

| Scanner         | Manejo correcto de archivos inaccesibles              |

| Scanner         | Resultados consistentes                               |

| Recomendaciones | Explicación de cada candidato                         |

| Recomendaciones | Estimación de espacio recuperable                     |

| Cleanup         | Preview obligatorio                                   |

| Cleanup         | Auditoría de operaciones                              |

| Cleanup         | Recuperación cuando se utilice cuarentena             |

| Multiplataforma | Tests nativos en Windows y Linux                      |

| Rendimiento     | Memoria acotada                                       |

| UX              | La interfaz no se bloquea                             |

| Distribución    | Instalador y portable                                 |



\# \*\*18. Mi recomendación sobre el orden real de trabajo\*\*



Hay algo que quiero destacar: \*\*no debemos empezar desarrollando el limpiador\*\*.



La prioridad debería ser conseguir que Aegis sea extraordinariamente bueno analizando el almacenamiento.



Si el scanner proporciona información incorrecta, el motor de recomendaciones trabajará con datos incorrectos. Si el motor de recomendaciones clasifica mal los archivos, el limpiador se vuelve peligroso.



Por eso seguiría esta dependencia:



\## \*\*Orden de construcción\*\*



\*\*Filesystem Intelligence\*\*



Conocer correctamente el almacenamiento.



\*\*Storage Analysis\*\*



Comprender y representar los datos.



\*\*Deterministic Intelligence\*\*



Identificar oportunidades reales de limpieza.



\*\*Security Authorization\*\*



Demostrar que cada operación está permitida.



\*\*Safe Cleanup\*\*



Ejecutar y verificar las operaciones.



\## \*\*19. Próximo paso: desarrollar la Etapa 0\*\*



Considero que la Etapa 0 debe convertirse en nuestro primer entregable técnico formal.



La dividiría en cinco tareas:



1\. Crear el workspace Cargo y establecer las dependencias.

2\. Crear los crates y definir sus dependencias permitidas.

3\. Implementar los contratos de `aegis-core`.

4\. Implementar la primera versión de `aegis-security`.

5\. Integrar Tauri, React y SQLite.



Los primeros tests deberían demostrar que el sistema puede distinguir entre:



\- Una ubicación dentro del alcance.

\- Una ubicación fuera del alcance.

\- Una ubicación protegida.

\- Un archivo desconocido.

\- Un candidato autorizado.

\- Un candidato cuya identidad ha cambiado.



Antes de implementar un solo limpiador real, estas pruebas deben funcionar.



\*\*Conclusión:\*\* Aegis debe construirse como un motor de conocimiento del almacenamiento con una capacidad de limpieza restringida, no como un limpiador al que posteriormente le agregamos seguridad.



Esta diferencia es la que puede convertirlo en una herramienta realmente sólida y confiable.



Mi siguiente paso recomendado es desarrollar el \*\*paquete de implementación de la Etapa 0\*\*, incluyendo el `Cargo.toml` del workspace, los `Cargo.toml` individuales, el grafo definitivo de dependencias, los primeros modelos Rust compilables, las migraciones SQLite iniciales, la configuración Tauri y el conjunto inicial de tests de seguridad. Así tendremos una base ejecutable sobre la que construir el resto de Aegis.

