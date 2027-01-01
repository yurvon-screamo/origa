//! `/assistant`: how to connect a chatbot to Origa over MCP.

use leptos::prelude::*;

use crate::assistant;
use crate::assistant::EndpointBox;
use crate::components::seo::{PageMeta, SchemaOrg, breadcrumb_schema};
use crate::content::Locale;

#[component]
pub fn AssistantPage() -> impl IntoView {
    let locale = expect_context::<Locale>();
    let c = locale.content();
    let breadcrumb = breadcrumb_schema(
        locale,
        &[(c.breadcrumb_home, "/"), (c.assistant_h2, "/assistant")],
    );
    // The page as a WebPage with the service it describes (schema.org).
    let web_page = serde_json::json!({
        "@context": "https://schema.org",
        "@type": "WebPage",
        "name": c.assistant_h2,
        "description": c.assistant_desc,
        "inLanguage": locale.as_str(),
        "mainEntity": {
            "@type": "WebApplication",
            "name": "Origa MCP Server",
            "applicationCategory": "EducationalApplication",
            "url": assistant::MCP_ENDPOINT,
            "operatingSystem": "Any"
        }
    })
    .to_string();

    view! {
        <PageMeta locale path="/assistant" title=c.assistant_title description=c.assistant_desc/>
        <SchemaOrg json=breadcrumb/>
        <SchemaOrg json=web_page/>

        <article class="legal-doc assistant-page">
            <div class="assistant-page__endpoint">
                <EndpointBox locale/>
            </div>
            <div class="legal-doc__body" inner_html=assistant::page_html(locale)/>
        </article>
    }
}
