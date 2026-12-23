'use client';

import { create } from 'zbsearch';
import { useStaticSearch } from 'fumadocs-core/search/client';
import {
  SearchDialog,
  SearchDialogClose,
  SearchDialogContent,
  SearchDialogHeader,
  SearchDialogIcon,
  SearchDialogInput,
  SearchDialogList,
  SearchDialogOverlay,
  type SharedProps,
} from 'fumadocs-ui/components/dialog/search';
import { useI18n } from 'fumadocs-ui/contexts/i18n';

function initDB() {
  return create({
    language: 'english',
    schema: {
      _: 'string',
    },
  });
}

export default function HekmaSearchDialog(props: SharedProps) {
  const { locale } = useI18n();
  const { data, error, isLoading, onSearchChange, search } = useStaticSearch({
    initDB,
    locale,
  });

  return (
    <SearchDialog
      data={data}
      error={error}
      isLoading={isLoading}
      onSearchChange={onSearchChange}
      search={search}
      {...props}
    >
      <SearchDialogOverlay />
      <SearchDialogContent>
        <SearchDialogHeader>
          <SearchDialogIcon />
          <SearchDialogInput />
          <SearchDialogClose />
        </SearchDialogHeader>
        <SearchDialogList />
      </SearchDialogContent>
    </SearchDialog>
  );
}
