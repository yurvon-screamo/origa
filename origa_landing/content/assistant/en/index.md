# Origa in your AI assistant

Connect Origa to ChatGPT, Gemini, Claude or any other chatbot that supports remote MCP servers. The chatbot then reads your learning data and works with it inside the conversation, with the same account you use in the app.

## How to connect

1. Open the connector or MCP settings of your chatbot and add a custom remote MCP server with the endpoint below.
2. The chatbot opens the Origa sign-in page. Sign in with Google, Apple, Yandex or email and password. A new account is created on the same page.
3. Approve the access the chatbot asks for and return to the chat. The connection is ready.

## Endpoint

```text
https://api.origa.jp/mcp
```

A phrase to paste into the chatbot:

> Connect Origa (https://api.origa.jp/mcp) as an MCP server, then show me my statistics and what I should practise today.

## What the chatbot can do

- Report your statistics, weak spots with reasons, today's due queue and your coverage of JLPT N5 to N1, with a readiness forecast.
- Run today's review in the chat and record each rating in the app.
- Add words, kanji, grammar and counters, a textbook lesson or a whole JLPT set.
- Find the words you do not know yet in any text you paste.
- Check a story or a listening script against the vocabulary you already know.
- Check your writing and turn the unknown words into cards.
- Prepare a mock test from your weak spots and record the result.
- Plan the daily load for your minutes per day and your goal date.
- Collect vocabulary for a situation: an interview, a doctor visit, a city office, a trip.

## What it gets access to

The chatbot receives only what you approve on the consent page: reading your learning data, recording reviews, or changing your material and settings. The chatbot never sees your password. Every call is written to an audit log.

## Revoke access

The [connections page](https://api.origa.jp/oauth/connections) lists every connected application. Revoking a connection asks you to confirm; after the confirmation the chatbot's token stops working at once.
