//! Interface no idioma do sistema: português, inglês ou espanhol (padrão: inglês).
//!
//! A variável de ambiente `MDVIEW_LANG` (ex.: `en`, `pt-BR`, `es`) força um idioma.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Pt,
    Es,
}

impl Lang {
    /// Idioma da interface do sistema operacional.
    pub fn detect() -> Self {
        std::env::var("MDVIEW_LANG")
            .ok()
            .or_else(sys_locale::get_locale)
            .map(|tag| Self::from_tag(&tag))
            .unwrap_or(Lang::En)
    }

    pub fn from_tag(tag: &str) -> Self {
        let t = tag.trim().to_ascii_lowercase();
        if t.starts_with("pt") {
            Lang::Pt
        } else if t.starts_with("es") {
            Lang::Es
        } else {
            Lang::En
        }
    }

    /// Código BCP-47 para o atributo `lang` do HTML.
    pub fn tag(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Pt => "pt-BR",
            Lang::Es => "es",
        }
    }

    pub fn t(self) -> &'static Strings {
        match self {
            Lang::En => &EN,
            Lang::Pt => &PT,
            Lang::Es => &ES,
        }
    }
}

/// Textos da interface. Os que contêm HTML estão marcados com `_html`.
pub struct Strings {
    pub document_type: &'static str,
    pub toc_title: &'static str,
    pub thumbs_html: &'static str,
    pub find_placeholder: &'static str,
    pub find_none: &'static str,
    pub find_prev: &'static str,
    pub find_next: &'static str,
    pub find_clear: &'static str,
    pub export_pdf: &'static str,
    pub print: &'static str,
    pub pdf_dialog_title: &'static str,
    pub pdf_failed: &'static str,
    pub search_button: &'static str,
    pub search_hint: &'static str,
    pub search_on_title: &'static str,
    pub search_on_html: &'static str,
    pub search_off_title: &'static str,
    pub search_off_html: &'static str,
    pub search_denied: &'static str,
    pub welcome_drop: &'static str,
    pub drop_here: &'static str,
    pub open_button: &'static str,
    pub open_dialog_title: &'static str,
    pub markdown_files: &'static str,
    pub integrate_button: &'static str,
    pub integrate_hint: &'static str,
    pub ready_hint_html: &'static str,
    pub cannot_open: &'static str,
    pub unavailable: &'static str,
    pub registered_title: &'static str,
    pub registered_html: &'static str,
    pub preview_on_html: &'static str,
    pub preview_missing_html: &'static str,
    pub unregistered_title: &'static str,
    pub unregistered_html: &'static str,
    pub failed: &'static str,
    pub windows_only_html: &'static str,
}

static EN: Strings = Strings {
    document_type: "Markdown Document",
    toc_title: "Contents",
    find_placeholder: "Find in document",
    find_none: "No results",
    find_prev: "Previous (Shift+F3)",
    find_next: "Next (F3)",
    find_clear: "Clear search",
    export_pdf: "Export PDF",
    print: "Print",
    pdf_dialog_title: "Export as PDF",
    pdf_failed: "The PDF could not be created.",
    thumbs_html: "<p><b>Thumbnails:</b> switch File Explorer to <b>Large icons</b> to see the first page of each <code>.md</code> file.</p>",
    search_button: "Enable content search",
    search_hint: "Lets the Start menu and File Explorer find words inside your .md files. Asks for administrator permission once.",
    search_on_title: "✓ Content search enabled",
    search_on_html: "<p>Windows now indexes the text of <code>.md</code> files. New and edited files are picked up automatically; \
        to include existing ones right away, open <b>Indexing Options → Advanced → Rebuild</b>.</p>",
    search_off_title: "Content search disabled",
    search_off_html: "<p>Windows no longer indexes the text of <code>.md</code> files.</p>",
    search_denied: "Administrator permission was not granted, so nothing was changed.",
    welcome_drop: "Drop a Markdown file here, or",
    drop_here: "Drop a Markdown file onto this window.",
    open_button: "Open file…",
    open_dialog_title: "Open Markdown file",
    markdown_files: "Markdown files",
    integrate_button: "Integrate with File Explorer",
    integrate_hint: "Open .md files with a double-click and see them formatted in the File Explorer preview pane.",
    ready_hint_html: "In File Explorer, double-click a <code>.md</code> file to open it, \
        or select it and press <kbd>Alt</kbd>+<kbd>P</kbd> to preview it.",
    cannot_open: "Could not open the file",
    unavailable: "File unavailable",
    registered_title: "✓ Integrated with File Explorer",
    registered_html: "<p><code>.md</code> files now list MdView under <b>Open with</b>.</p>\
        <p>If another app was already the default, right-click a <code>.md</code> file → \
        <b>Open with → Choose another app → MdView → Always</b>.</p>",
    preview_on_html: "<p>The <b>preview pane</b> is enabled: select a <code>.md</code> file and press \
        <kbd>Alt</kbd>+<kbd>P</kbd> in File Explorer.</p>",
    preview_missing_html: "<p><code>mdview_preview.dll</code> was not found next to the executable, \
        so the preview pane was not enabled.</p>",
    unregistered_title: "Integration removed",
    unregistered_html: "<p>MdView is no longer associated with <code>.md</code> files, \
        and the preview pane handler was removed.</p>",
    failed: "Failed",
    windows_only_html: "<h1>Windows only</h1><p>File Explorer integration is only available on Windows.</p>",
};

static PT: Strings = Strings {
    document_type: "Documento Markdown",
    toc_title: "Sumário",
    find_placeholder: "Buscar no documento",
    find_none: "Nada encontrado",
    find_prev: "Anterior (Shift+F3)",
    find_next: "Próximo (F3)",
    find_clear: "Limpar busca",
    export_pdf: "Exportar PDF",
    print: "Imprimir",
    pdf_dialog_title: "Exportar como PDF",
    pdf_failed: "Não foi possível criar o PDF.",
    thumbs_html: "<p><b>Miniaturas:</b> no Explorador, use a exibição <b>Ícones grandes</b> para ver a primeira página de cada <code>.md</code>.</p>",
    search_button: "Ativar busca no conteúdo",
    search_hint: "Faz o menu Iniciar e o Explorador encontrarem palavras dentro dos seus arquivos .md. Pede permissão de administrador uma vez.",
    search_on_title: "✓ Busca no conteúdo ativada",
    search_on_html: "<p>O Windows passa a indexar o texto dos arquivos <code>.md</code>. Arquivos novos ou alterados entram sozinhos; \
        para incluir já os existentes, abra <b>Opções de Indexação → Avançado → Recriar</b>.</p>",
    search_off_title: "Busca no conteúdo desativada",
    search_off_html: "<p>O Windows não indexa mais o texto dos arquivos <code>.md</code>.</p>",
    search_denied: "A permissão de administrador não foi concedida; nada foi alterado.",
    welcome_drop: "Arraste um arquivo Markdown para cá, ou",
    drop_here: "Arraste um arquivo Markdown para esta janela.",
    open_button: "Abrir arquivo…",
    open_dialog_title: "Abrir arquivo Markdown",
    markdown_files: "Arquivos Markdown",
    integrate_button: "Integrar ao Explorador de Arquivos",
    integrate_hint: "Abra arquivos .md com duplo clique e veja-os formatados no painel de visualização do Explorador.",
    ready_hint_html: "No Explorador de Arquivos, dê dois cliques num <code>.md</code> para abri-lo, \
        ou selecione-o e tecle <kbd>Alt</kbd>+<kbd>P</kbd> para ver a prévia.",
    cannot_open: "Não foi possível abrir o arquivo",
    unavailable: "Arquivo indisponível",
    registered_title: "✓ Integrado ao Explorer",
    registered_html: "<p>Arquivos <code>.md</code> agora mostram o MdView em <b>Abrir com</b>.</p>\
        <p>Se outro programa já era o padrão, clique com o botão direito num <code>.md</code> → \
        <b>Abrir com → Escolher outro aplicativo → MdView → Sempre</b>.</p>",
    preview_on_html: "<p>O <b>painel de visualização</b> está ativo: selecione um <code>.md</code> e \
        pressione <kbd>Alt</kbd>+<kbd>P</kbd> no Explorer.</p>",
    preview_missing_html: "<p>O arquivo <code>mdview_preview.dll</code> não está ao lado do executável, \
        então o painel de visualização não foi ativado.</p>",
    unregistered_title: "Integração removida",
    unregistered_html: "<p>O MdView não está mais associado a arquivos <code>.md</code>, \
        e a prévia do painel de visualização foi removida.</p>",
    failed: "Falhou",
    windows_only_html: "<h1>Somente no Windows</h1><p>A integração com o Explorer só existe no Windows.</p>",
};

static ES: Strings = Strings {
    document_type: "Documento Markdown",
    toc_title: "Contenido",
    find_placeholder: "Buscar en el documento",
    find_none: "Sin resultados",
    find_prev: "Anterior (Mayús+F3)",
    find_next: "Siguiente (F3)",
    find_clear: "Borrar búsqueda",
    export_pdf: "Exportar PDF",
    print: "Imprimir",
    pdf_dialog_title: "Exportar como PDF",
    pdf_failed: "No se pudo crear el PDF.",
    thumbs_html: "<p><b>Miniaturas:</b> en el Explorador, usa la vista <b>Iconos grandes</b> para ver la primera página de cada <code>.md</code>.</p>",
    search_button: "Activar búsqueda en el contenido",
    search_hint: "Permite que el menú Inicio y el Explorador encuentren palabras dentro de tus archivos .md. Pide permiso de administrador una vez.",
    search_on_title: "✓ Búsqueda en el contenido activada",
    search_on_html: "<p>Windows ahora indexa el texto de los archivos <code>.md</code>. Los archivos nuevos o editados se incluyen solos; \
        para incluir ya los existentes, abre <b>Opciones de indización → Opciones avanzadas → Reconstruir</b>.</p>",
    search_off_title: "Búsqueda en el contenido desactivada",
    search_off_html: "<p>Windows ya no indexa el texto de los archivos <code>.md</code>.</p>",
    search_denied: "No se concedió el permiso de administrador; no se cambió nada.",
    welcome_drop: "Arrastra un archivo Markdown aquí, o",
    drop_here: "Arrastra un archivo Markdown a esta ventana.",
    open_button: "Abrir archivo…",
    open_dialog_title: "Abrir archivo Markdown",
    markdown_files: "Archivos Markdown",
    integrate_button: "Integrar con el Explorador de archivos",
    integrate_hint: "Abre archivos .md con doble clic y míralos con formato en el panel de vista previa del Explorador.",
    ready_hint_html: "En el Explorador de archivos, haz doble clic en un <code>.md</code> para abrirlo, \
        o selecciónalo y pulsa <kbd>Alt</kbd>+<kbd>P</kbd> para la vista previa.",
    cannot_open: "No se pudo abrir el archivo",
    unavailable: "Archivo no disponible",
    registered_title: "✓ Integrado con el Explorador",
    registered_html: "<p>Los archivos <code>.md</code> ahora muestran MdView en <b>Abrir con</b>.</p>\
        <p>Si otra aplicación ya era la predeterminada, haz clic derecho en un <code>.md</code> → \
        <b>Abrir con → Elegir otra aplicación → MdView → Siempre</b>.</p>",
    preview_on_html: "<p>El <b>panel de vista previa</b> está activo: selecciona un <code>.md</code> y \
        pulsa <kbd>Alt</kbd>+<kbd>P</kbd> en el Explorador.</p>",
    preview_missing_html: "<p>No se encontró <code>mdview_preview.dll</code> junto al ejecutable, \
        por lo que el panel de vista previa no se activó.</p>",
    unregistered_title: "Integración eliminada",
    unregistered_html: "<p>MdView ya no está asociado a los archivos <code>.md</code> \
        y se eliminó la vista previa del panel.</p>",
    failed: "Error",
    windows_only_html: "<h1>Solo en Windows</h1><p>La integración con el Explorador solo existe en Windows.</p>",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags() {
        assert_eq!(Lang::from_tag("pt-BR"), Lang::Pt);
        assert_eq!(Lang::from_tag("pt_PT.UTF-8"), Lang::Pt);
        assert_eq!(Lang::from_tag("es-MX"), Lang::Es);
        assert_eq!(Lang::from_tag("en-US"), Lang::En);
        assert_eq!(Lang::from_tag("de-DE"), Lang::En);
    }
}
