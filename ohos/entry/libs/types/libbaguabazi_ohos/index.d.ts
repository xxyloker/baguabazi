export const initStore: (dbPath: string) => string;
export const judge: (requestJson: string) => string;
export const saveRecord: (requestJson: string) => string;
export const listRecords: (limit: string) => string;
export const deleteRecord: (id: string) => string;
export const provinces: () => string;
export const cities: (province: string) => string;
export const findCity: (province: string, city: string) => string;
