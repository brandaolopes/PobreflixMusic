<script lang="ts">
	import SettingsPaneHeader from './SettingsPaneHeader.svelte';
	import {
		createSaveSmtpSettingsMutation,
		getSmtpSettingsQuery
	} from '$lib/features/settings/queries/SectionSettingsQueries.svelte';
	import Card from '$lib/ui/Card.svelte';
	import QueryBoundary from '$lib/ui/QueryBoundary.svelte';
	import SaveBar from '$lib/ui/SaveBar.svelte';
	import SecretField from '$lib/ui/SecretField.svelte';
	import SelectField from '$lib/ui/SelectField.svelte';
	import TextField from '$lib/ui/TextField.svelte';
	import ToggleRow from '$lib/ui/ToggleRow.svelte';
	import NumberField from '$lib/ui/NumberField.svelte';
	import { SECRET_MASK } from '$lib/ui/secretMask';
	import { createSettingsSection } from '$lib/ui/settingsSection.svelte';

	const section = createSettingsSection(
		getSmtpSettingsQuery(),
		createSaveSmtpSettingsMutation(),
		{ savedMessage: 'Saved.' }
	);
</script>

<div class="space-y-5">
	<SettingsPaneHeader
		title="SMTP"
		description="Send a notification email when a requested album’s download finishes importing."
	/>
	<Card variant="bordered" as="section">
		<QueryBoundary query={section} what="the SMTP settings">
			{#snippet children(draft)}
				<div class="mt-2 flex flex-col gap-5">
					<ToggleRow
						label="Turn on download-completed email"
						description="While off, no notification email is ever sent."
						bind:checked={draft.enabled}
					/>

					<TextField
						label="SMTP host"
						type="url"
						mono
						placeholder="smtp.example.com"
						help="Host DroppedNeedle sends notification email through."
						bind:value={draft.host}
						error={section.fieldError('host', 'SMTP host')}
					/>

					<div class="grid gap-4 md:grid-cols-2">
						<NumberField
							label="Port"
							help="587 for STARTTLS, 465 for implicit TLS, 25 plain."
							bind:value={draft.port}
							min={1}
							max={65535}
							error={section.fieldError('port', 'Port')}
						/>
						<ToggleRow
							label="Use TLS"
							description="STARTTLS on 587, implicit TLS on 465."
							bind:checked={draft.tls}
						/>
					</div>

					<TextField
						label="Username"
						placeholder="SMTP username (optional)"
						help="Leave empty for no AUTH."
						bind:value={draft.username}
						error={section.fieldError('username', 'Username')}
					/>
					<SecretField
						label="Password"
						mask={SECRET_MASK}
						placeholder="SMTP password (optional)"
						help="Encrypted at rest. Leave empty for no AUTH."
						bind:value={draft.password}
						error={section.fieldError('password', 'Password')}
					/>

					<div class="grid gap-4 md:grid-cols-2">
						<TextField
							label="From address"
							type="email"
							placeholder="droppedneedle@example.com"
							help="Address shown to recipients."
							bind:value={draft.from_email}
							error={section.fieldError('from_email', 'From address')}
						/>
						<TextField
							label="From name"
							placeholder="DroppedNeedle"
							help="Name shown to recipients."
							bind:value={draft.from_name}
							error={section.fieldError('from_name', 'From name')}
						/>
					</div>

					<TextField
						label="Public base URL"
						type="url"
						mono
						placeholder="https://music.example.com"
						help="Used to build the “listen to the album” button in the email. Leave empty for a relative link."
						bind:value={draft.base_url}
						error={section.fieldError('base_url', 'Public base URL')}
					/>

					<SaveBar {...section.bar} />
				</div>
			{/snippet}
		</QueryBoundary>
	</Card>
</div>
