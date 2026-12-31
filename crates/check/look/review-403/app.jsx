// Reference renders of the text-like controls (issue #403), light theme, for visual comparison only (not shipped). Each block has
// the same label, description, hint, value and message as the Headla gallery demo it is paired with. A block whose name ends in
// -hover or -focus is put in that state by run.mjs before its picture is taken.
import React from 'react';
import { createRoot } from 'react-dom/client';
import { MantineProvider, TextInput, Textarea, NumberInput, PasswordInput, PinInput, FileInput, Input, Stack } from '@mantine/core';
import '@mantine/core/styles.css';

const about = 'I write about gardens and the birds that visit them.';
const pin = (props) => (
  <Input.Wrapper label="Sign-in code" error={props.error ? 'Enter all six digits.' : undefined}>
    <PinInput length={6} aria-label="Sign-in code" {...props} />
  </Input.Wrapper>
);

function App() {
  return (
    <MantineProvider forceColorScheme="light" theme={{ fontFamily: 'Inter, "Inter Fallback", sans-serif' }}>
      <Stack gap="xl" p="md" maw={340} data-ref="root">
        <div data-ref="text-input"><TextInput label="Name" description="Shown on the site" placeholder="Your name" defaultValue="Ada" /></div>
        <div data-ref="text-input-empty"><TextInput label="Name" placeholder="Your name" /></div>
        <div data-ref="text-input-hover"><TextInput label="Name" placeholder="Your name" /></div>
        <div data-ref="text-input-focus"><TextInput label="Name" placeholder="Your name" /></div>
        <div data-ref="text-input-error"><TextInput label="Name" placeholder="Your name" error="Enter a name." /></div>
        <div data-ref="text-input-disabled"><TextInput label="Name" defaultValue="Ada" disabled /></div>
        <div data-ref="textarea"><Textarea label="About" description="Two or three lines about you" defaultValue={about} autosize minRows={3} /></div>
        <div data-ref="textarea-focus"><Textarea label="About" description="Two or three lines about you" defaultValue={about} autosize minRows={3} /></div>
        <div data-ref="textarea-error"><Textarea label="Summary" placeholder="Write a short summary" error="Enter some text." autosize minRows={3} /></div>
        <div data-ref="textarea-disabled"><Textarea label="Summary" defaultValue="This text cannot be changed." disabled autosize minRows={3} /></div>
        <div data-ref="number-input"><NumberInput label="Quantity" placeholder="0 to 10" defaultValue={3} min={0} max={10} /></div>
        <div data-ref="number-input-focus"><NumberInput label="Quantity" placeholder="0 to 10" defaultValue={3} min={0} max={10} /></div>
        <div data-ref="number-input-error"><NumberInput label="Quantity" placeholder="0 to 10" min={0} max={10} error="Enter a number from 0 to 10." /></div>
        <div data-ref="number-input-disabled"><NumberInput label="Quantity" defaultValue={3} disabled /></div>
        <div data-ref="password-input"><PasswordInput label="Password" description="At least 15 characters, and not a common password." placeholder="Your password" /></div>
        <div data-ref="password-input-focus"><PasswordInput label="Password" description="At least 15 characters, and not a common password." placeholder="Your password" /></div>
        <div data-ref="password-input-shown"><PasswordInput label="Password" defaultValue="correct horse" visible /></div>
        <div data-ref="password-input-error"><PasswordInput label="Password" defaultValue="short" error="Use at least 15 characters." /></div>
        <div data-ref="password-input-disabled"><PasswordInput label="Password" defaultValue="a long passphrase" disabled /></div>
        <div data-ref="pin-input">{pin({})}</div>
        <div data-ref="pin-input-focus">{pin({})}</div>
        <div data-ref="pin-input-error">{pin({ defaultValue: '123', error: true })}</div>
        <div data-ref="pin-input-disabled">{pin({ defaultValue: '123456', disabled: true })}</div>
        <div data-ref="file-input"><FileInput label="Attachment" placeholder="Choose a file or drop it here" multiple /></div>
        <div data-ref="file-input-hover"><FileInput label="Attachment" placeholder="Choose a file or drop it here" multiple /></div>
        <div data-ref="file-input-chosen"><FileInput label="Attachment" defaultValue={new File(['x'], 'report.pdf', { type: 'application/pdf' })} clearable /></div>
        <div data-ref="file-input-error"><FileInput label="Attachment" placeholder="Choose a file or drop it here" error="Choose a file." /></div>
        <div data-ref="file-input-disabled"><FileInput label="Attachment" placeholder="Choose a file or drop it here" disabled /></div>
      </Stack>
    </MantineProvider>
  );
}

createRoot(document.getElementById('root')).render(<App />);
